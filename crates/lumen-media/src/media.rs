//! Private preview-cache format shared by the GUI and the isolated decoder.
use image::{AnimationDecoder, ImageDecoder};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::Path,
};

pub const MAX_INPUT: u64 = 64 * 1024 * 1024;
pub const MAX_FRAMES: usize = 120;
pub const MAX_RGBA: usize = 64 * 1024 * 1024;
const MAGIC: &[u8; 8] = b"LUMEN005";
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct FrameInfo {
    pub width: u32,
    pub height: u32,
    pub delay_ms: u32,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Info {
    pub source_width: u32,
    pub source_height: u32,
    pub page: u32,
    pub pages: u32,
    /// 0 = infinite; otherwise total plays, including the first pass.
    pub plays: u32,
    pub frames: Vec<FrameInfo>,
}
pub struct Media {
    pub info: Info,
    pub pixels: Vec<Vec<u8>>,
}
pub fn frame_at(info: &Info, elapsed: u64) -> usize {
    let duration = info
        .frames
        .iter()
        .map(|f| f.delay_ms as u64)
        .sum::<u64>()
        .max(1);
    if info.plays > 0 && elapsed >= duration.saturating_mul(info.plays as u64) {
        return info.frames.len().saturating_sub(1);
    }
    let mut within = elapsed % duration;
    for (index, f) in info.frames.iter().enumerate() {
        if within < f.delay_ms as u64 {
            return index;
        }
        within -= f.delay_ms as u64;
    }
    0
}
pub fn valid_id(id: &str) -> bool {
    id.starts_with("asset-")
        && id.ends_with(".lmp")
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
        && !id.contains("..")
}
fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn read_cache(root: &Path, id: &str) -> Result<Media, String> {
    if !valid_id(id) {
        return Err("Invalid preview identifier".into());
    }
    let path = root.join(id);
    let meta = std::fs::symlink_metadata(&path).map_err(error)?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > MAX_RGBA as u64 + 65536 {
        return Err("Preview cache file limit".into());
    }
    let mut file = std::fs::File::open(path).map_err(error)?;
    let mut magic = [0; 8];
    file.read_exact(&mut magic).map_err(error)?;
    if &magic != MAGIC {
        return Err("Preview cache signature".into());
    }
    let mut size = [0; 4];
    file.read_exact(&mut size).map_err(error)?;
    let len = u32::from_le_bytes(size) as usize;
    if len > 65524 {
        return Err("Preview metadata limit".into());
    }
    let mut json = vec![0; len];
    file.read_exact(&mut json).map_err(error)?;
    let info: Info = serde_json::from_slice(&json).map_err(error)?;
    if info.frames.is_empty()
        || info.frames.len() > MAX_FRAMES
        || info.page == 0
        || info.page > info.pages
    {
        return Err("Invalid preview metadata".into());
    }
    let mut pixels = Vec::new();
    let mut total = 0;
    for f in &info.frames {
        if f.width == 0
            || f.height == 0
            || f.width > 2048
            || f.height > 2048
            || !(20..=60000).contains(&f.delay_ms)
        {
            return Err("Preview dimensions/delay limit".into());
        }
        let bytes = f.width as usize * f.height as usize * 4;
        total += bytes;
        if total > MAX_RGBA {
            return Err("Preview decoded memory limit".into());
        }
        let mut rgba = vec![0; bytes];
        file.read_exact(&mut rgba).map_err(error)?;
        pixels.push(rgba);
    }
    let mut tail = [0];
    if file.read(&mut tail).map_err(error)? != 0 {
        return Err("Unexpected preview data".into());
    }
    Ok(Media { info, pixels })
}
pub fn save_cache(root: &Path, media: &Media) -> Result<String, String> {
    save_owned_cache(root, media, "")
}
pub fn save_owned_cache(root: &Path, media: &Media, owner: &str) -> Result<String, String> {
    store_preview(root, media, owner)?.into_id()
}

pub enum CacheWrite {
    Stored { id: String, bytes: u64 },
    Full { required: u64, deficit: u64 },
}

impl CacheWrite {
    fn into_id(self) -> Result<String, String> {
        match self {
            Self::Stored { id, .. } => Ok(id),
            Self::Full { .. } => Err("Preview disk budget reached".into()),
        }
    }
}

fn cache_limit(value: Option<&str>) -> u64 {
    value
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|mib| (16..=2048).contains(mib))
        .unwrap_or(256)
        * 1024
        * 1024
}

pub fn store_preview(root: &Path, media: &Media, owner: &str) -> Result<CacheWrite, String> {
    if !owner.is_empty() && (owner.len() != 16 || !owner.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err("Invalid cache owner".into());
    }
    save_with_prefix(root, media, &format!("asset-{owner}"))
}

pub fn transfer(root: &Path, rgba: image::RgbaImage) -> Result<String, String> {
    let dimensions = rgba.dimensions();
    save_with_prefix(root, &single(rgba, dimensions, 1, 1), "asset-show-")?.into_id()
}

pub fn take_transfer(root: &Path, id: &str) -> Result<Media, String> {
    if !valid_id(id) || !id.starts_with("asset-show-") {
        return Err("Invalid display transfer".into());
    }
    let path = root.join(id);
    let meta = std::fs::symlink_metadata(&path).map_err(error)?;
    if !meta.is_file() || meta.len() > 2048 * 2048 * 4 + 65536 {
        return Err("Display transfer size limit".into());
    }
    let result = read_cache(root, id);
    let _ = std::fs::remove_file(path);
    let media = result?;
    if media.info.frames.len() != 1 {
        return Err("Expected a single frame".into());
    }
    Ok(media)
}

fn save_with_prefix(root: &Path, media: &Media, prefix: &str) -> Result<CacheWrite, String> {
    let limit = cache_limit(std::env::var("LUMEN_PREVIEW_CACHE_MIB").ok().as_deref());
    write_bounded(root, media, prefix, limit)
}

fn write_bounded(
    root: &Path,
    media: &Media,
    prefix: &str,
    limit: u64,
) -> Result<CacheWrite, String> {
    let json = serde_json::to_vec(&media.info).map_err(error)?;
    let bytes =
        (MAGIC.len() + 4 + json.len() + media.pixels.iter().map(Vec::len).sum::<usize>()) as u64;
    write_asset(root, prefix, limit, bytes, None, |file| {
        file.write_all(MAGIC)?;
        file.write_all(&(json.len() as u32).to_le_bytes())?;
        file.write_all(&json)?;
        for rgba in &media.pixels {
            file.write_all(rgba)?;
        }
        Ok(())
    })
}

const VEC_MAGIC: &[u8; 8] = b"LUMENV01";
const MAX_VECTOR: usize = 2 * 1024 * 1024;
pub struct VectorAsset<'a> {
    pub width: u32,
    pub height: u32,
    pub data: &'a [u8],
}

impl VectorAsset<'_> {
    fn bytes(&self) -> Result<u64, String> {
        if self.data.is_empty()
            || self.data.len() > MAX_VECTOR
            || !(1..=8192).contains(&self.width)
            || !(1..=4096).contains(&self.height)
        {
            return Err("Vector asset limit".into());
        }
        Ok(16 + self.data.len() as u64)
    }
    fn write(&self, file: &mut std::fs::File) -> std::io::Result<()> {
        let mut header = [0; 16];
        header[..8].copy_from_slice(VEC_MAGIC);
        header[8..12].copy_from_slice(&self.width.to_le_bytes());
        header[12..].copy_from_slice(&self.height.to_le_bytes());
        file.write_all(&header)?;
        file.write_all(self.data)
    }
}

pub fn store_vector(
    root: &Path,
    owner: &str,
    w: u32,
    h: u32,
    data: &[u8],
    name: Option<&str>,
) -> Result<CacheWrite, String> {
    if name.is_some_and(|n| !is_vector(n) || !n.starts_with("asset-0000000000000000V7")) {
        return Err("Invalid block id".into());
    }
    let asset = VectorAsset {
        width: w,
        height: h,
        data,
    };
    let limit = cache_limit(std::env::var("LUMEN_PREVIEW_CACHE_MIB").ok().as_deref());
    write_asset(
        root,
        &vector_prefix(owner)?,
        limit,
        asset.bytes()?,
        name,
        |file| asset.write(file),
    )
}

fn vector_prefix(owner: &str) -> Result<String, String> {
    if owner.len() != 16 || !owner.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Invalid cache owner".into());
    }
    Ok(format!("asset-{owner}V7"))
}

/// Reserve each private filename before measuring shared disk usage. One
/// directory pass per batch. Other writers can already see our reservations.
/// Each result has an independent lifetime, including refusals and partial IO.
pub fn store_vectors(
    root: &Path,
    owner: &str,
    items: &[VectorAsset<'_>],
) -> Result<Vec<Result<CacheWrite, String>>, String> {
    let limit = cache_limit(std::env::var("LUMEN_PREVIEW_CACHE_MIB").ok().as_deref());
    vector_batch(root, owner, items, limit)
}
fn vector_batch(
    root: &Path,
    owner: &str,
    items: &[VectorAsset<'_>],
    limit: u64,
) -> Result<Vec<Result<CacheWrite, String>>, String> {
    if items.len() > 64 {
        return Err("Vector batch size".into());
    }
    let prefix = vector_prefix(owner)?;
    let mut names = std::collections::HashSet::with_capacity(items.len());
    let files: Vec<Result<_, String>> = items
        .iter()
        .map(|item| {
            let bytes = item.bytes()?;
            let file = reserve(root, &prefix, bytes)?;
            names.insert(file.path().file_name().unwrap().to_owned());
            Ok((file, bytes))
        })
        .collect();
    let mut used = usage(root, |name| names.contains(name))?;
    Ok(files
        .into_iter()
        .zip(items)
        .map(|(entry, item)| {
            let (file, bytes) = entry?;
            let result = publish(root, file, used, limit, bytes, None, |file| {
                item.write(file)
            })?;
            if matches!(result, CacheWrite::Stored { .. }) {
                used = used.saturating_add(bytes);
            }
            Ok(result)
        })
        .collect())
}
pub fn is_vector(id: &str) -> bool {
    valid_id(id) && id.get(22..24) == Some("V7")
}
pub fn read_vector(root: &Path, id: &str) -> Result<(u32, u32, Vec<u8>), String> {
    if !is_vector(id) {
        return Err("Invalid vector ID".into());
    }
    let path = root.join(id);
    let meta = std::fs::symlink_metadata(&path).map_err(error)?;
    if !meta.is_file()
        || meta.file_type().is_symlink()
        || !(17..=MAX_VECTOR as u64 + 16).contains(&meta.len())
    {
        return Err("Invalid vector file".into());
    }
    let mut file = std::fs::File::open(path).map_err(error)?;
    let mut header = [0u8; 16];
    file.read_exact(&mut header).map_err(error)?;
    let w = u32::from_le_bytes(header[8..12].try_into().unwrap());
    let h = u32::from_le_bytes(header[12..].try_into().unwrap());
    if &header[..8] != VEC_MAGIC || !(1..=8192).contains(&w) || !(1..=4096).contains(&h) {
        return Err("Invalid vector header".into());
    }
    let mut buf = vec![0; meta.len() as usize - 16];
    file.read_exact(&mut buf).map_err(error)?;
    Ok((w, h, buf))
}

fn write_asset(
    root: &Path,
    prefix: &str,
    limit: u64,
    bytes: u64,
    name: Option<&str>,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> Result<CacheWrite, String> {
    if bytes > limit {
        return Ok(CacheWrite::Full {
            required: bytes,
            deficit: bytes - limit,
        });
    }
    let file = reserve(root, prefix, bytes)?;
    let used = usage(root, |name| Some(name) == file.path().file_name())?;
    publish(root, file, used, limit, bytes, name, write)
}

fn reserve(root: &Path, prefix: &str, bytes: u64) -> Result<tempfile::NamedTempFile, String> {
    let file = tempfile::Builder::new()
        .prefix(prefix)
        .suffix(".lmp")
        .tempfile_in(root)
        .map_err(error)?;
    file.as_file().set_len(bytes).map_err(error)?;
    Ok(file)
}
fn usage(root: &Path, skip: impl Fn(&std::ffi::OsStr) -> bool) -> Result<u64, String> {
    let mut size = 0u64;
    for e in std::fs::read_dir(root).map_err(error)? {
        let e = e.map_err(error)?;
        let name = e.file_name();
        if name.to_string_lossy().ends_with(".lmp") && !skip(&name) {
            match e.metadata() {
                Ok(meta) => size = size.saturating_add(meta.len()),
                Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
                Err(err) => return Err(error(err)),
            }
        }
    }
    Ok(size)
}
fn publish(
    root: &Path,
    mut file: tempfile::NamedTempFile,
    used: u64,
    limit: u64,
    bytes: u64,
    name: Option<&str>,
    write: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> Result<CacheWrite, String> {
    let size = used.saturating_add(bytes);
    if size > limit {
        return Ok(CacheWrite::Full {
            required: bytes,
            deficit: size - limit,
        });
    }
    write(file.as_file_mut()).map_err(error)?;
    file.flush().map_err(error)?;
    let path = if let Some(name) = name {
        let target = root.join(name);
        file.persist_noclobber(&target).map_err(error)?;
        target
    } else {
        file.keep().map_err(error)?.1
    };
    Ok(CacheWrite::Stored {
        id: path.file_name().unwrap().to_string_lossy().into_owned(),
        bytes,
    })
}
fn resize(rgba: image::RgbaImage, edge: u32) -> image::RgbaImage {
    if rgba.width() <= edge && rgba.height() <= edge {
        rgba
    } else {
        image::DynamicImage::ImageRgba8(rgba)
            .resize(edge, edge, image::imageops::FilterType::Triangle)
            .into_rgba8()
    }
}
pub fn single(rgba: image::RgbaImage, source: (u32, u32), page: u32, pages: u32) -> Media {
    let rgba = resize(rgba, 2048);
    Media {
        info: Info {
            source_width: source.0,
            source_height: source.1,
            page,
            pages,
            plays: 1,
            frames: vec![FrameInfo {
                width: rgba.width(),
                height: rgba.height(),
                delay_ms: 100,
            }],
        },
        pixels: vec![rgba.into_raw()],
    }
}
pub fn decode(path: &Path, page: u32) -> Result<Media, String> {
    let meta = std::fs::metadata(path).map_err(error)?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_INPUT {
        return Err("File limit: 64 MiB".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(error)?
        .take(MAX_INPUT + 1)
        .read_to_end(&mut bytes)
        .map_err(error)?;
    if bytes.len() as u64 > MAX_INPUT {
        return Err("File grew beyond limit".into());
    }
    if bytes.starts_with(b"%PDF-") {
        let page = lumen_platform::render_pdf(&bytes, page)?;
        return Ok(single(page.rgba, page.source_size, page.page, page.pages));
    }
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("Image limit: 32 MiB".into());
    }
    let format = image::guess_format(&bytes).map_err(error)?;
    if !matches!(
        format,
        image::ImageFormat::Png
            | image::ImageFormat::Jpeg
            | image::ImageFormat::WebP
            | image::ImageFormat::Gif
    ) {
        return Err("Unsupported image format".into());
    }
    let dims = image::ImageReader::with_format(std::io::Cursor::new(&bytes), format)
        .into_dimensions()
        .map_err(error)?;
    if dims.0 == 0
        || dims.1 == 0
        || dims.0 > 16384
        || dims.1 > 16384
        || dims.0 as u64 * dims.1 as u64 > 64 * 1024 * 1024
    {
        return Err("Image limit: 16384 per edge / 64M pixels".into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(320 * 1024 * 1024);
    if format == image::ImageFormat::Gif {
        let mut decoder =
            image::codecs::gif::GifDecoder::new(std::io::Cursor::new(&bytes)).map_err(error)?;
        decoder.set_limits(limits).map_err(error)?;
        let plays = gif_plays(&bytes);
        let mut media = Media {
            info: Info {
                source_width: dims.0,
                source_height: dims.1,
                page: 1,
                pages: 1,
                plays,
                frames: vec![],
            },
            pixels: vec![],
        };
        let mut total = 0;
        for frame in decoder.into_frames() {
            if media.pixels.len() >= MAX_FRAMES {
                return Err("GIF limit: 120 frames".into());
            }
            let frame = frame.map_err(error)?;
            let (n, d) = frame.delay().numer_denom_ms();
            let delay_ms = (n / d.max(1)).clamp(20, 60000);
            let rgba = resize(frame.into_buffer(), 1024);
            total += rgba.len();
            if total > MAX_RGBA {
                return Err("GIF decoded frame budget: 64 MiB".into());
            }
            media.info.frames.push(FrameInfo {
                width: rgba.width(),
                height: rgba.height(),
                delay_ms,
            });
            media.pixels.push(rgba.into_raw());
        }
        if media.pixels.is_empty() {
            return Err("Empty GIF".into());
        }
        Ok(media)
    } else {
        let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
        reader.limits(limits);
        Ok(single(
            reader.decode().map_err(error)?.into_rgba8(),
            dims,
            1,
            1,
        ))
    }
}

// Netscape's count is repetitions AFTER the initial play. No extension means once.
// Walk GIF blocks, never search inside compressed pixels for a magic substring.
fn gif_plays(bytes: &[u8]) -> u32 {
    if bytes.len() < 13 {
        return 1;
    }
    let mut pos = 13
        + if bytes[10] & 0x80 != 0 {
            3 * (1usize << ((bytes[10] & 7) + 1))
        } else {
            0
        };
    while pos < bytes.len() {
        let kind = bytes[pos];
        pos += 1;
        let mut looping = false;
        match kind {
            0x21 => {
                if pos >= bytes.len() {
                    break;
                }
                let label = bytes[pos];
                pos += 1;
                if label == 0xff && bytes.get(pos) == Some(&11) {
                    looping = bytes
                        .get(pos + 1..pos + 12)
                        .is_some_and(|s| s == b"NETSCAPE2.0" || s == b"ANIMEXTS1.0");
                    pos += 12;
                }
            }
            0x2c => {
                if pos + 9 > bytes.len() {
                    break;
                }
                let packed = bytes[pos + 8];
                pos += 9;
                if packed & 0x80 != 0 {
                    pos += 3 * (1usize << ((packed & 7) + 1));
                }
                pos += 1; // LZW minimum code size
            }
            _ => break,
        }
        while pos < bytes.len() {
            let len = bytes[pos] as usize;
            pos += 1;
            if len == 0 {
                break;
            }
            if pos + len > bytes.len() {
                return 1;
            }
            if looping && len == 3 && bytes[pos] == 1 {
                let repeats = u16::from_le_bytes([bytes[pos + 1], bytes[pos + 2]]) as u32;
                return if repeats == 0 { 0 } else { repeats + 1 };
            }
            pos += len;
        }
    }
    1
}

/// Decode inline PNG, never a path or a URL. Check dimensions before allocating.
pub fn widget_png(encoded: &str) -> Result<image::RgbaImage, String> {
    use base64::Engine;
    if encoded.len() > 524288 {
        return Err("PNG 超出限制".into());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|e| e.to_string())?;
    let mut decoder =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(16 << 20);
    decoder.limits(limits);
    decoder
        .decode()
        .map(|p| p.into_rgba8())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod disk_budget_tests {
    use super::*;

    #[test]
    fn vector_batch_preserves_partial_success_budget_and_cleanup() {
        let asset = |size| VectorAsset {
            width: 4,
            height: 2,
            data: &[42; 32][..size],
        };
        for limit in 16..100 {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            std::fs::write(root.join("other.lmp"), [0; 12]).unwrap();
            let batch = [asset(5), asset(0), asset(30), asset(2)];
            let results = vector_batch(root, "0123456789abcdef", &batch, limit).unwrap();
            let mut used = 12;
            let mut files = 1;
            for (item, result) in batch.iter().zip(results) {
                if item.data.is_empty() {
                    assert!(result.is_err());
                    continue;
                }
                let required = item.data.len() as u64 + 16;
                match result.unwrap() {
                    CacheWrite::Stored { id, bytes } => {
                        assert!(used + required <= limit);
                        assert_eq!(bytes, required);
                        assert_eq!(read_vector(root, &id).unwrap().2, item.data);
                        used += required;
                        files += 1;
                    }
                    CacheWrite::Full { required, deficit } => {
                        assert_eq!(deficit, used + required - limit)
                    }
                }
            }
            assert_eq!(std::fs::read_dir(root).unwrap().count(), files);
            assert_eq!(usage(root, |_| false).unwrap(), used);
        }
    }
    #[test]
    fn limits_are_bounded_and_invalid_settings_revert_to_default() {
        for value in [
            None,
            Some("15"),
            Some("2049"),
            Some("12.5"),
            Some("invalid"),
        ] {
            assert_eq!(cache_limit(value), 256 << 20);
        }
        assert_eq!(cache_limit(Some("16")), 16 << 20);
        assert_eq!(cache_limit(Some("2048")), 2048 << 20);
    }

    #[test]
    fn includes_headers_and_refused_write_leaves_other_files_intact() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let media = single(image::RgbaImage::new(4, 5), (4, 5), 1, 1);
        let size = 80 + 12 + serde_json::to_vec(&media.info).unwrap().len() as u64;
        let CacheWrite::Stored { id, bytes } = write_bounded(root, &media, "asset-", size).unwrap()
        else {
            panic!("exact fit refused");
        };
        assert_eq!(bytes, size);
        assert_eq!(std::fs::metadata(root.join(&id)).unwrap().len(), size);
        let CacheWrite::Full { required, deficit } =
            write_bounded(root, &media, "asset-", 2 * size - 1).unwrap()
        else {
            panic!("header overflow accepted");
        };
        assert_eq!((required, deficit), (size, 1));
        assert_eq!(std::fs::read_dir(root).unwrap().count(), 1);
        assert!(read_cache(root, &id).is_ok());
    }
}

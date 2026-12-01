//! Protocol v1 inline image bytes and v1/v2 formula sources. Current Neovim uses v3 asset IDs.
use super::Raster;
use base64::{engine::general_purpose::STANDARD, Engine};
pub fn render(source: &str, foreground: &str, inline: bool) -> Result<Raster, String> {
    let rgba = lumen_media::math::render(source, foreground, inline)?;
    Ok(Raster {
        width: rgba.width(),
        height: rgba.height(),
        handle: crate::raster::Image::from_rgba(rgba.width(), rgba.height(), rgba.into_raw()),
    })
}

pub(super) fn render_image(encoded: &str) -> Result<Raster, String> {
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
        handle: crate::raster::Image::from_rgba(rgba.width(), rgba.height(), rgba.into_raw()),
    })
}

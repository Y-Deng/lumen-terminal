//! Deterministic fixtures used only by explicit acceptance mode and tests.
use base64::Engine;
pub fn prepare(dir: &std::path::Path) -> Result<(), String> {
    let mut seed = 0x12345678u32;
    let large = image::RgbImage::from_fn(5000, 600, |x, _| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let noise = (seed & 127) as u8;
        if x < 2500 {
            image::Rgb([180 + noise / 2, noise / 2, noise / 3])
        } else {
            image::Rgb([noise / 3, 180 + noise / 2, noise / 2])
        }
    });
    large
        .save(dir.join("large.png"))
        .map_err(|e| e.to_string())?;
    let file = std::fs::File::create(dir.join("animation.gif")).map_err(|e| e.to_string())?;
    let mut encoder = image::codecs::gif::GifEncoder::new(file);
    encoder
        .set_repeat(image::codecs::gif::Repeat::Infinite)
        .map_err(|e| e.to_string())?;
    for rgb in [[240, 40, 30, 255], [30, 220, 60, 255]] {
        let frame = image::Frame::from_parts(
            image::RgbaImage::from_pixel(320, 200, image::Rgba(rgb)),
            0,
            0,
            image::Delay::from_numer_denom_ms(1200, 1),
        );
        encoder.encode_frame(frame).map_err(|e| e.to_string())?;
    }
    let pdf = base64::engine::general_purpose::STANDARD
        .decode(include_str!("../tests/preview.pdf.b64").trim())
        .map_err(|e| e.to_string())?;
    std::fs::write(dir.join("preview.pdf"), pdf).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("scroll-image.md"),
        format!(
            "![large](large.png)\n\n{}",
            "Scrolling below an image\n".repeat(80)
        ),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

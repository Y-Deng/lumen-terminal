use lumen_iced::media::*;
use std::io::Write;
#[test]
fn large_images_are_bounded_and_cache_roundtrips() {
    let dir = tempfile::tempdir().unwrap();
    lumen_iced::fixtures::prepare(dir.path()).unwrap();
    assert!(
        std::fs::metadata(dir.path().join("large.png"))
            .unwrap()
            .len()
            > 2 * 1024 * 1024
    );
    let image = decode(&dir.path().join("large.png"), 1).unwrap();
    assert_eq!(image.info.source_width, 5000);
    assert_eq!(image.info.frames[0].width, 2048);
    let id = save_cache(dir.path(), &image).unwrap();
    let loaded = read_cache(dir.path(), &id).unwrap();
    assert_eq!(loaded.pixels, image.pixels);
    assert!(read_cache(dir.path(), "../asset-escape.lmp").is_err());
    std::fs::OpenOptions::new()
        .append(true)
        .open(dir.path().join(&id))
        .unwrap()
        .write_all(b"x")
        .unwrap();
    assert!(read_cache(dir.path(), &id).is_err());
}
#[test]
fn gif_animation_timing_and_loop_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    lumen_iced::fixtures::prepare(dir.path()).unwrap();
    let mut animation = decode(&dir.path().join("animation.gif"), 1).unwrap();
    assert_eq!(animation.info.frames.len(), 2);
    assert_eq!(animation.info.plays, 0);
    assert_ne!(animation.pixels[0], animation.pixels[1]);
    assert_eq!(frame_at(&animation.info, 1199), 0);
    assert_eq!(frame_at(&animation.info, 1200), 1);
    assert_eq!(frame_at(&animation.info, 2400), 0);
    animation.info.plays = 2;
    assert_eq!(frame_at(&animation.info, 4800), 1);
}
#[test]
fn invalid_cache_and_image_fail_closed() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("asset-bad.lmp"), b"bad header").unwrap();
    assert!(read_cache(dir.path(), "asset-bad.lmp").is_err());
    std::fs::write(dir.path().join("bad.png"), b"not an image").unwrap();
    assert!(decode(&dir.path().join("bad.png"), 1).is_err());
    let f = std::fs::File::create(dir.path().join("huge.png")).unwrap();
    f.set_len(MAX_INPUT + 1).unwrap();
    assert!(decode(&dir.path().join("huge.png"), 1).is_err());
    for id in [
        "C:/asset-a.lmp",
        "asset-../a.lmp",
        "asset-a.lmp:stream",
        "asset-\\a.lmp",
    ] {
        assert!(!valid_id(id));
    }
}

#[test]
fn gif_without_loop_extension_plays_once_and_frame_limits_reject() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("once.gif");
    {
        let mut encoder =
            image::codecs::gif::GifEncoder::new(std::fs::File::create(&path).unwrap());
        encoder
            .encode_frame(image::Frame::new(image::RgbaImage::from_pixel(
                2,
                2,
                image::Rgba([255, 0, 0, 255]),
            )))
            .unwrap();
    }
    assert_eq!(decode(&path, 1).unwrap().info.plays, 1);
    {
        let mut encoder =
            image::codecs::gif::GifEncoder::new(std::fs::File::create(&path).unwrap());
        encoder
            .set_repeat(image::codecs::gif::Repeat::Finite(2))
            .unwrap();
        encoder
            .encode_frame(image::Frame::new(image::RgbaImage::new(2, 2)))
            .unwrap();
    }
    assert_eq!(decode(&path, 1).unwrap().info.plays, 3);
    {
        let mut encoder =
            image::codecs::gif::GifEncoder::new(std::fs::File::create(&path).unwrap());
        for _ in 0..121 {
            encoder
                .encode_frame(image::Frame::new(image::RgbaImage::new(2, 2)))
                .unwrap();
        }
    }
    assert!(decode(&path, 1).err().unwrap().contains("120 frames"));
}
#[test]
#[cfg(any(windows, unix))]
fn isolated_helper_renders_pdf_pages_and_rejects_bad_pages() {
    let dir = tempfile::tempdir().unwrap();
    lumen_iced::fixtures::prepare(dir.path()).unwrap();
    for (page, channel) in [(1, 0), (2, 1)] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_lumen-media"))
            .arg(dir.path().join("preview.pdf"))
            .arg(page.to_string())
            .env("LUMEN_MEDIA_DIR", dir.path())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stdout)
        );
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let decoded = read_cache(dir.path(), value["id"].as_str().unwrap()).unwrap();
        assert_eq!(decoded.info.pages, 2);
        assert_eq!(decoded.info.page, page);
        assert_eq!(decoded.info.frames[0].width, 2048);
        assert!(
            decoded.pixels[0]
                .chunks_exact(4)
                .filter(|p| p[channel] > 180 && p[2] < 100)
                .count()
                > 100000
        );
    }
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_lumen-media"))
        .arg(dir.path().join("preview.pdf"))
        .arg("3")
        .env("LUMEN_MEDIA_DIR", dir.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
}

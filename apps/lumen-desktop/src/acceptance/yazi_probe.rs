//! Opt-in real ConPTY capture, isolated files/config only.
#[test]
#[ignore = "requires LUMEN_PROBE_RUNTIME and a new LUMEN_YAZI_PROBE_DIR"]
fn yazi_image_to_text_cleanup() {
    use crate::{
        backend::{Output, Session},
        core::Core,
    };
    use lumen_core::graphics::{Stream, Token};
    use std::{
        path::PathBuf,
        time::{Duration, Instant},
    };
    let root = PathBuf::from(std::env::var_os("LUMEN_PROBE_RUNTIME").unwrap());
    let dir = PathBuf::from(std::env::var_os("LUMEN_YAZI_PROBE_DIR").unwrap());
    std::fs::create_dir(&dir).expect("Use a new isolated probe directory");
    std::fs::create_dir(dir.join("temp")).unwrap();
    std::fs::create_dir(dir.join("files")).unwrap();
    image::RgbaImage::from_pixel(320, 200, image::Rgba([240, 30, 20, 255]))
        .save(dir.join("files/01-image.png"))
        .unwrap();
    std::fs::write(dir.join("files/02-text.txt"), "LUMEN_YAZI_TEXT_PREVIEW\n").unwrap();
    let session = Session::spawn(&root, "powershell", &dir, 158, 42, true).unwrap();
    let mut core = Core::new(158, 42);
    let mut stream = Stream::default();
    let mut capture = Vec::new();
    let mut protocols = Vec::new();
    let mut pump = |core: &mut Core, until: &dyn Fn(&Core) -> bool| {
        let deadline = Instant::now() + Duration::from_secs(15);
        while Instant::now() < deadline {
            while let Ok(output) = session.output.try_recv() {
                if let Output::Bytes(bytes) = output {
                    capture.extend_from_slice(&bytes);
                    for token in stream.feed(&bytes) {
                        match token {
                            Token::Kitty(v) => protocols.push(format!(
                                "kitty: {}",
                                String::from_utf8_lossy(
                                    v.split(|b| *b == b';').next().unwrap_or(&[])
                                )
                            )),
                            Token::Sixel(v) => protocols.push(format!("sixel: {} bytes", v.len())),
                            _ => {}
                        }
                    }
                    for reply in core.feed(&bytes) {
                        session.write(reply).unwrap();
                    }
                }
            }
            if until(core) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    pump(&mut core, &|c| c.plain_text().contains("PS "));
    session
        .write(
            format!(
                "yazi '{}'\r",
                dir.join("files").to_string_lossy().replace('\'', "''")
            )
            .into_bytes(),
        )
        .unwrap();
    pump(&mut core, &|c| !c.graphics.pictures.is_empty());
    let before = core.graphics.pictures.len();
    session.write(b"j".to_vec()).unwrap();
    pump(&mut core, &|c| {
        c.plain_text().contains("LUMEN_YAZI_TEXT_PREVIEW") && c.graphics.pictures.is_empty()
    });
    let after = core.graphics.pictures.len();
    let text = core.plain_text();
    session.write(b"k".to_vec()).unwrap();
    pump(&mut core, &|c| !c.graphics.pictures.is_empty());
    core.resize(110, 27);
    session.resize(110, 27).unwrap();
    let resized = Instant::now();
    pump(&mut core, &|_| resized.elapsed() > Duration::from_secs(1));
    session.write(b"j".to_vec()).unwrap();
    pump(&mut core, &|c| {
        c.plain_text().contains("LUMEN_YAZI_TEXT_PREVIEW") && c.graphics.pictures.is_empty()
    });
    let after_resize = core.graphics.pictures.len();
    let remnants: Vec<_> = core.graphics.pictures.iter().map(|p| {
        serde_json::json!({"id":p.id,"column":p.column,"row":p.row,"left":p.left,"right":p.right.min(p.cell_width()),"top":p.top,"bottom":p.bottom.min(p.cell_height())})
    }).collect();
    core.resize(158, 42);
    session.resize(158, 42).unwrap();
    let enlarged = Instant::now();
    pump(&mut core, &|_| enlarged.elapsed() > Duration::from_secs(1));
    let after_enlarge = core.graphics.pictures.len();
    std::fs::write(dir.join("stream.bin"), capture).unwrap();
    let report = serde_json::json!({"before":before,"after":after,"afterResize":after_resize,"afterEnlarge":after_enlarge,"remnants":remnants,"text":text,"protocols":protocols,"graphicsErrors":core.graphics.errors});
    std::fs::write(
        dir.join("result.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
    session.write(b"q".to_vec()).unwrap();
    assert!(before > 0, "Yazi never displayed the PNG");
    assert!(
        text.contains("LUMEN_YAZI_TEXT_PREVIEW"),
        "Yazi did not select the text fixture"
    );
    assert_eq!(
        after, 0,
        "Image survives selecting a text file; inspect isolated stream.bin"
    );
    assert_eq!(
        after_resize, 0,
        "Resize leaves old SIXEL outside the preview"
    );
    assert_eq!(after_enlarge, 0, "Enlarging resurrects stale SIXEL pixels");
}

fn main() {
    #[cfg(all(windows, target_env = "msvc"))]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        windows::embed();
    }
}

#[cfg(all(windows, target_env = "msvc"))]
mod windows {
    use resvg::{
        tiny_skia::{Pixmap, Transform},
        usvg,
    };
    use std::{env, fs, path::PathBuf, process::Command};

    // Rune uses 32 and 128. Explorer picks other sizes to match view and DPI.
    const SIZES: [u32; 10] = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];

    // ICO DIBs contain a bottom-up BGRA bitmap and a padded 1-bit AND mask.
    // Keep these uncompressed up to 128px for native LoadImageW at startup.
    fn dib(image: &Pixmap) -> Vec<u8> {
        let n = image.width();
        let stride = n.div_ceil(32) * 4;
        let header = [40, n, 2 * n, 1 | (32 << 16), 0, n * n * 4, 0, 0, 0, 0];
        let mut bytes: Vec<u8> = header.into_iter().flat_map(u32::to_le_bytes).collect();
        let mut mask = vec![0; (stride * n) as usize];
        for (y, row) in image.pixels().rchunks_exact(n as usize).enumerate() {
            for (x, pixel) in row.iter().enumerate() {
                let p = pixel.demultiply();
                bytes.extend([p.blue(), p.green(), p.red(), p.alpha()]);
                if p.alpha() == 0 {
                    mask[y * stride as usize + x / 8] |= 0x80 >> (x % 8);
                }
            }
        }
        bytes.extend(mask);
        bytes
    }

    fn icon() -> Vec<u8> {
        let parse = |svg| usvg::Tree::from_str(svg, &usvg::Options::default()).unwrap();
        let regular = parse(include_str!("icons/lumen.svg"));
        let compact = parse(include_str!("icons/lumen-small.svg"));
        let mut ico = vec![0, 0, 1, 0, SIZES.len() as u8, 0];
        ico.resize(6 + 16 * SIZES.len(), 0);
        for (i, n) in SIZES.into_iter().enumerate() {
            let tree = if n <= 32 { &compact } else { &regular };
            let scale = n as f32 / tree.size().width();
            let mut px = Pixmap::new(n, n).unwrap();
            resvg::render(tree, Transform::from_scale(scale, scale), &mut px.as_mut());
            let frame = if n == 256 {
                px.encode_png().unwrap()
            } else {
                dib(&px)
            };
            let offset = ico.len() as u32;
            let at = 6 + i * 16;
            // ICO represents a 256px side as zero.
            ico[at..at + 8].copy_from_slice(&[n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
            ico[at + 8..at + 12].copy_from_slice(&(frame.len() as u32).to_le_bytes());
            ico[at + 12..at + 16].copy_from_slice(&offset.to_le_bytes());
            ico.extend(frame);
        }
        ico
    }

    pub(super) fn embed() {
        println!("cargo:rerun-if-changed=icons");
        println!("cargo:rerun-if-env-changed=RC");
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        fs::write(out.join("lumen.ico"), icon()).unwrap();
        let version = env!("CARGO_PKG_VERSION");
        let build = env!("CARGO_PKG_VERSION_PRE")
            .rsplit('.')
            .next()
            .unwrap()
            .parse::<u16>()
            .unwrap_or(0);
        let numeric = format!(
            "{},{},{},{build}",
            env!("CARGO_PKG_VERSION_MAJOR"),
            env!("CARGO_PKG_VERSION_MINOR"),
            env!("CARGO_PKG_VERSION_PATCH")
        );
        let rc = include_str!("icons/lumen.rc.in")
            .replace("@NUMERIC@", &numeric)
            .replace("@VERSION@", version);
        fs::write(out.join("lumen.rc"), rc).unwrap();
        let compiler = env::var_os("RC")
            .map(PathBuf::from)
            .or_else(|| {
                let sdk = find_msvc_tools::find_windows_sdk(env::consts::ARCH)?;
                sdk.path().map(|p| p.join("rc.exe")).find(|p| p.is_file())
            })
            .unwrap_or_else(|| "rc.exe".into());
        let status = Command::new(&compiler)
            .current_dir(&out)
            .args(["/nologo", "/fo", "lumen.res", "lumen.rc"])
            .status()
            .unwrap_or_else(|e| {
                panic!("Cannot run {compiler:?} ({e}). Install the Windows SDK or set RC.")
            });
        assert!(
            status.success(),
            "Windows resource compiler failed: {status}"
        );
        println!(
            "cargo:rustc-link-arg-bin=lumen-rune={}",
            out.join("lumen.res").display()
        );
    }
}

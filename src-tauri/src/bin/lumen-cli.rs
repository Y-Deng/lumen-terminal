//! Explicit file-to-terminal image transport. No server and no frontend file access.
use base64::{engine::general_purpose::STANDARD, Engine};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

const MAX_BYTES: u64 = 4 * 1024 * 1024;

fn packet(path: &Path, width: u16, protocol: &str) -> Result<String, String> {
    if !(1..=160).contains(&width) {
        return Err("Width must be between 1 and 160 terminal cells".into());
    }
    let ext = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp") {
        return Err(
            "Use a PNG, JPEG, GIF, or WebP image (SVG is supported by the Neovim plugin)".into(),
        );
    }
    let file = File::open(path).map_err(|e| format!("Cannot open image: {e}"))?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Err("Image must be a regular file no larger than 4 MiB".into());
    }
    let mut data = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.is_empty() || data.len() as u64 > MAX_BYTES {
        return Err("Image is empty or exceeds 4 MiB".into());
    }
    match protocol {
        "kitty" => {
            if ext != "png" {
                return Err("Kitty CLI transport requires PNG; the terminal also accepts raw RGB/RGBA from other tools".into());
            }
            let encoded = STANDARD.encode(&data);
            let mut output = String::new();
            let chunks: Vec<_> = encoded.as_bytes().chunks(4096).collect();
            for (index, chunk) in chunks.iter().enumerate() {
                let header = if index == 0 {
                    format!("a=T,f=100,q=2,c={width},")
                } else {
                    String::new()
                };
                output.push_str(&format!(
                    "\x1b_G{header}m={};{}\x1b\\",
                    u8::from(index + 1 < chunks.len()),
                    std::str::from_utf8(chunk).unwrap()
                ));
            }
            output.push_str("\r\n");
            return Ok(output);
        }
        "sixel" => return sixel(&data, width),
        "iip" => {}
        _ => return Err("Protocol must be kitty, sixel, or iip".into()),
    }
    let name = STANDARD.encode(
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .as_bytes(),
    );
    Ok(format!("\x1b]1337;File=name={name};size={};width={width};height=auto;preserveAspectRatio=1;inline=1:{}\x07\r\n", data.len(), STANDARD.encode(data)))
}

// Small, deterministic 64-color SIXEL encoder for the bundled CLI. The terminal
// decoder is independent and accepts up to 4096 palette entries from other tools.
fn sixel(data: &[u8], cells: u16) -> Result<String, String> {
    use std::fmt::Write as _;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    decoder.set_limits(png::Limits {
        bytes: 32 * 1024 * 1024,
    });
    let mut reader = decoder
        .read_info()
        .map_err(|_| "SIXEL CLI input must be a valid PNG")?;
    let info = reader.info();
    if info.width == 0
        || info.height == 0
        || u64::from(info.width) * u64::from(info.height) > 4_194_304
    {
        return Err("PNG exceeds 4 megapixels".into());
    }
    let mut pixels = vec![0; reader.output_buffer_size().ok_or("PNG size overflow")?];
    let frame = reader.next_frame(&mut pixels).map_err(|_| "Invalid PNG")?;
    let channels = frame.color_type.samples();
    let w = (u32::from(cells) * 8).min(frame.width) as usize;
    let h = ((u64::from(frame.height) * w as u64 / u64::from(frame.width)).max(1)) as usize;
    let mut indexed = vec![255u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let at = ((y * frame.height as usize / h) * frame.width as usize
                + x * frame.width as usize / w)
                * channels;
            let (r, g, b, a) = match frame.color_type {
                png::ColorType::Rgb => (pixels[at], pixels[at + 1], pixels[at + 2], 255),
                png::ColorType::Rgba => {
                    (pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3])
                }
                png::ColorType::Grayscale => (pixels[at], pixels[at], pixels[at], 255),
                png::ColorType::GrayscaleAlpha => {
                    (pixels[at], pixels[at], pixels[at], pixels[at + 1])
                }
                _ => return Err("Unexpected PNG color format".into()),
            };
            if a >= 128 {
                indexed[y * w + x] = ((r >> 6) << 4) | ((g >> 6) << 2) | (b >> 6);
            }
        }
    }
    let mut output = format!("\x1bP0;1q\"1;1;{w};{h}");
    for color in 0..64 {
        write!(
            output,
            "#{color};2;{};{};{}",
            ((color >> 4) & 3) * 100 / 3,
            ((color >> 2) & 3) * 100 / 3,
            (color & 3) * 100 / 3
        )
        .unwrap();
    }
    for band in (0..h).step_by(6) {
        let mut colors = [false; 64];
        for &color in &indexed[band * w..((band + 6).min(h)) * w] {
            if color < 64 {
                colors[color as usize] = true;
            }
        }
        for (color, used) in colors.iter().enumerate() {
            if !used {
                continue;
            }
            write!(output, "#{color}").unwrap();
            let mut previous = 0u8;
            let mut count = 0;
            for x in 0..w {
                let mut value = 0;
                for row in 0..6 {
                    if band + row < h && indexed[(band + row) * w + x] as usize == color {
                        value |= 1 << row;
                    }
                }
                let byte = value + 63;
                if byte != previous && count > 0 {
                    sixel_run(&mut output, previous, count);
                    count = 0;
                }
                previous = byte;
                count += 1;
            }
            sixel_run(&mut output, previous, count);
            output.push('$');
        }
        if band + 6 < h {
            output.push('-');
        }
        if output.len() > 32 * 1024 * 1024 {
            return Err("Encoded SIXEL exceeds 32 MiB".into());
        }
    }
    output.push_str("\x1b\\\r\n");
    Ok(output)
}

fn sixel_run(output: &mut String, byte: u8, count: usize) {
    use std::fmt::Write as _;
    if count > 3 {
        write!(output, "!{count}{}", byte as char).unwrap();
    } else {
        for _ in 0..count {
            output.push(byte as char);
        }
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() < 2 || args.len() % 2 != 0 || args.first().is_none_or(|v| v != "image") {
        return Err(
            "Usage: lumen-cli image <path> [--width <1..160>] [--protocol kitty|sixel|iip]".into(),
        );
    }
    let mut width = 64;
    let mut protocol = "iip";
    for pair in args[2..].chunks(2) {
        match pair[0].to_str() {
            Some("--width") => {
                width = pair[1]
                    .to_str()
                    .and_then(|v| v.parse::<u16>().ok())
                    .ok_or("Invalid width")?
            }
            Some("--protocol") => protocol = pair[1].to_str().ok_or("Invalid protocol")?,
            _ => return Err("Expected --width or --protocol".into()),
        }
    }
    let output = packet(Path::new(&args[1]), width, protocol)?;
    io::stdout()
        .lock()
        .write_all(output.as_bytes())
        .map_err(|e| e.to_string())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("Lumen: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_encodes_data_and_name() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plot.png");
        std::fs::write(&path, b"test-data").unwrap();
        let result = packet(&path, 48, "iip").unwrap();
        assert!(result.starts_with("\x1b]1337;File=name=cGxvdC5wbmc="));
        assert!(result.contains(";width=48;"));
        assert!(result.ends_with("dGVzdC1kYXRh\x07\r\n"));
    }
    #[test]
    fn rejects_invalid_extension_and_width() {
        assert!(packet(Path::new("file.html"), 64, "iip").is_err());
        assert!(packet(Path::new("file.png"), 0, "iip").is_err());
        assert!(packet(Path::new("file.png"), 161, "iip").is_err());
    }
    #[test]
    fn rejects_oversize_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("large.png");
        File::create(&path).unwrap().set_len(MAX_BYTES + 1).unwrap();
        assert!(packet(&path, 64, "iip").unwrap_err().contains("4 MiB"));
    }
    #[test]
    fn kitty_chunking_and_sixel_encoder() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image.png");
        let file = File::create(&path).unwrap();
        let mut encoder = png::Encoder::new(file, 2, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(&[255, 0, 0, 0, 255, 0])
            .unwrap();
        let kitty = packet(&path, 32, "kitty").unwrap();
        assert!(kitty.contains("a=T,f=100,q=2,c=32,m=0;"));
        let sixel = packet(&path, 32, "sixel").unwrap();
        assert!(sixel.starts_with("\x1bP0;1q\"1;1;2;1"));
        assert!(sixel.ends_with("\x1b\\\r\n"));
    }
}

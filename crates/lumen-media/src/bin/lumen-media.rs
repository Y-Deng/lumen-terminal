//! Disposable file decoder. No shell commands, HTTP requests or external converters.
use std::{io::Read, path::PathBuf, time::Duration};
fn main() {
    // Bound a stuck OS decoder too; the parent also cancels superseded requests.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(20));
        std::process::exit(124);
    });
    let result = (|| -> Result<serde_json::Value, String> {
        let _limit = lumen_platform::memory_limit()?;
        let mut args = std::env::args_os().skip(1);
        let path = PathBuf::from(args.next().ok_or("Missing local file")?);
        let root = PathBuf::from(
            std::env::var_os("LUMEN_MEDIA_DIR").ok_or("Missing private preview directory")?,
        );
        if path.as_os_str() == "--math" {
            // Source travels over stdin, never a command line or a shell expansion.
            let mut input = Vec::new();
            std::io::stdin()
                .take(100_001)
                .read_to_end(&mut input)
                .map_err(|e| e.to_string())?;
            if input.len() > 100_000 {
                return Err("Math batch byte limit".into());
            }
            return lumen_media::preview::render_math(&root, &input);
        }
        let page = match args.next() {
            Some(arg) => arg
                .to_str()
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or("Invalid page number")?,
            None => 1,
        };
        lumen_media::preview::render_file(&root, &path, page)
    })();
    match result {
        Ok(value) => {
            println!("{value}");
            if value.get("error").is_some() {
                std::process::exit(1);
            }
        }
        Err(error) => {
            println!("{}", serde_json::json!({"error":error}));
            std::process::exit(1);
        }
    }
}

//! Disposable OpenCode rich-block raster worker.
use crate::rich::output;
use std::io::{Read, Write};
pub fn main() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(20));
        std::process::exit(124);
    });
    let result = (|| -> Result<(), String> {
        let _limit = lumen_platform::memory_limit()?;
        let mut input = Vec::new();
        std::io::stdin()
            .take(65_537)
            .read_to_end(&mut input)
            .map_err(|e| e.to_string())?;
        if input.len() > 65_536 {
            return Err("Request exceeds 64 KiB".into());
        }
        let bytes = output(serde_json::from_slice(&input).map_err(|e| e.to_string())?)?;
        std::io::stdout()
            .write_all(&bytes)
            .map_err(|e| e.to_string())
    })();
    if let Err(error) = result {
        eprintln!("Lumen render: {error}");
        std::process::exit(1);
    }
}

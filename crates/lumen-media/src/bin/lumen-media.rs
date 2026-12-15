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
            return render_math(&root, &input);
        }
        let page = match args.next() {
            Some(arg) => arg
                .to_str()
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or("Invalid page number")?,
            None => 1,
        };
        if path.to_string_lossy().starts_with("\\\\") {
            return Err("Network paths are not supported".into());
        }
        let media = lumen_media::media::decode(&path, page)?;
        let mut value = save(&root, &media, "")?;
        if value.get("id").is_some() {
            value["info"] = serde_json::to_value(media.info).map_err(|e| e.to_string())?;
        }
        Ok(value)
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

fn save(
    root: &std::path::Path,
    media: &lumen_media::media::Media,
    owner: &str,
) -> Result<serde_json::Value, String> {
    use lumen_media::media::{store_preview, CacheWrite};
    Ok(match store_preview(root, media, owner)? {
        CacheWrite::Stored { id, bytes } => serde_json::json!({"id":id,"bytes":bytes}),
        CacheWrite::Full { required, deficit } => serde_json::json!({
            "error":"Preview disk budget reached",
            "cache_required":required, "cache_deficit":deficit
        }),
    })
}

fn render_math(root: &std::path::Path, input: &[u8]) -> Result<serde_json::Value, String> {
    let owner = std::env::var("LUMEN_MATH_OWNER").unwrap_or_default();
    #[derive(serde::Deserialize)]
    struct Request {
        source: String,
        foreground: String,
        compact: bool,
        #[serde(default)]
        format: Option<String>,
        #[serde(default)]
        font: Option<String>,
    }
    let requests: Vec<Request> = serde_json::from_slice(input).map_err(|e| e.to_string())?;
    if requests.is_empty() || requests.len() > 24 {
        return Err("Math batch count limit".into());
    }
    let results: Vec<_> = requests
        .into_iter()
        .map(|r| {
            let result = (|| {
                let (rgba, baseline) = match r.format.as_deref() {
                    None | Some("math") => {
                        let m = lumen_media::math::render_measured(
                            &r.source,
                            &r.foreground,
                            r.compact,
                        )?;
                        (m.rgba, Some(m.baseline))
                    }
                    Some("heading") => (
                        lumen_media::math::render_heading_with_font(
                            &r.source,
                            &r.foreground,
                            r.font.as_deref(),
                        )?,
                        None,
                    ),
                    Some("table") => (
                        lumen_media::math::render_table_with_font(
                            &r.source,
                            &r.foreground,
                            r.font.as_deref(),
                        )?,
                        None,
                    ),
                    _ => return Err("Unknown preview format".into()),
                };
                let size = rgba.dimensions();
                let media = lumen_media::media::single(rgba, size, 1, 1);
                let mut value = save(root, &media, &owner)?;
                if value.get("id").is_some() {
                    value["width"] = size.0.into();
                    value["height"] = size.1.into();
                    value["baseline"] = serde_json::json!(baseline);
                }
                Ok::<_, String>(value)
            })();
            result.unwrap_or_else(|error| serde_json::json!({"error":error}))
        })
        .collect();
    Ok(serde_json::json!({"results":results}))
}

#[cfg(test)]
mod tests {
    #[test]
    fn math_batch_is_bounded_and_errors_are_per_item() {
        let dir = tempfile::tempdir().unwrap();
        assert!(super::render_math(dir.path(), b"[]").is_err());
        let batch = serde_json::json!([
            {"source":"\\pi^+\\pi^-","foreground":"#ffffff","compact":true},
            {"source":"\\input{secret}","foreground":"#ffffff","compact":true}
        ]);
        let result = super::render_math(dir.path(), &serde_json::to_vec(&batch).unwrap()).unwrap();
        let id = result["results"][0]["id"].as_str().unwrap();
        assert!(lumen_media::media::read_cache(dir.path(), id).is_ok());
        assert!(result["results"][1]["error"].is_string());
    }
}

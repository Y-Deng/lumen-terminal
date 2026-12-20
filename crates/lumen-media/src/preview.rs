//! Rendering requests shared by the one-shot decoder and the isolated Rune worker.
use std::path::Path;

pub fn render_file(root: &Path, path: &Path, page: u32) -> Result<serde_json::Value, String> {
    if path.to_string_lossy().starts_with("\\\\") {
        return Err("Network paths are not supported".into());
    }
    let media = crate::media::decode(path, page)?;
    let mut value = save(root, &media, "")?;
    if value.get("id").is_some() {
        value["info"] = serde_json::to_value(media.info).map_err(|e| e.to_string())?;
    }
    Ok(value)
}

fn save(
    root: &std::path::Path,
    media: &crate::media::Media,
    owner: &str,
) -> Result<serde_json::Value, String> {
    use crate::media::{CacheWrite, store_preview};
    Ok(match store_preview(root, media, owner)? {
        CacheWrite::Stored { id, bytes } => serde_json::json!({"id":id,"bytes":bytes}),
        CacheWrite::Full { required, deficit } => serde_json::json!({
            "error":"Preview disk budget reached",
            "cache_required":required, "cache_deficit":deficit
        }),
    })
}

pub fn render_math(root: &std::path::Path, input: &[u8]) -> Result<serde_json::Value, String> {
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
                        let m = crate::math::render_measured(&r.source, &r.foreground, r.compact)?;
                        (m.rgba, Some(m.baseline))
                    }
                    Some("heading") => (
                        crate::math::render_heading_with_font(
                            &r.source,
                            &r.foreground,
                            r.font.as_deref(),
                        )?,
                        None,
                    ),
                    Some("table") => (
                        crate::math::render_table_with_font(
                            &r.source,
                            &r.foreground,
                            r.font.as_deref(),
                        )?,
                        None,
                    ),
                    _ => return Err("Unknown preview format".into()),
                };
                let size = rgba.dimensions();
                let media = crate::media::single(rgba, size, 1, 1);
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
        assert!(crate::media::read_cache(dir.path(), id).is_ok());
        assert!(result["results"][1]["error"].is_string());
    }
}

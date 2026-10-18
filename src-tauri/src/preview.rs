use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
    time::UNIX_EPOCH,
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

const TEXT_LIMIT: u64 = 2 * 1024 * 1024;
const MEDIA_LIMIT: u64 = 64 * 1024 * 1024;

#[derive(Default)]
pub struct Previews(Mutex<HashMap<String, PathBuf>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    id: String,
    name: String,
    path: String,
    kind: String,
    mime: String,
    content: String,
    version: String,
    size: u64,
}

fn classify(path: &Path) -> Result<(&'static str, &'static str), String> {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "md" | "markdown" | "txt" => Ok(("markdown", "text/plain")),
        "tex" | "latex" => Ok(("latex", "text/plain")),
        "png" => Ok(("image", "image/png")),
        "jpg" | "jpeg" => Ok(("image", "image/jpeg")),
        "gif" => Ok(("image", "image/gif")),
        "webp" => Ok(("image", "image/webp")),
        "svg" => Ok(("image", "image/svg+xml")),
        "mp4" | "m4v" => Ok(("video", "video/mp4")),
        "webm" => Ok(("video", "video/webm")),
        "ogg" | "ogv" => Ok(("video", "video/ogg")),
        _ => Err("支持 Markdown、文本、LaTeX、PNG/JPEG/GIF/WebP/SVG 和 MP4/WebM/Ogg".into()),
    }
}

fn read_preview(id: &str, path: &Path, previous: Option<&str>) -> Result<Option<Preview>, String> {
    let (kind, mime) = classify(path)?;
    let file = File::open(path).map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("请选择普通文件".into());
    }
    let size = meta.len();
    let limit = if kind == "markdown" || kind == "latex" {
        TEXT_LIMIT
    } else {
        MEDIA_LIMIT
    };
    if size > limit {
        return Err(format!("文件过大：当前上限为 {} MB", limit / 1024 / 1024));
    }
    let modified = meta
        .modified()
        .map_err(|e| e.to_string())?
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let version = format!("{modified}:{size}");
    if previous == Some(version.as_str()) {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("文件读取期间超过大小上限".into());
    }
    let content = if kind == "markdown" || kind == "latex" {
        String::from_utf8(bytes)
            .map_err(|_| "文本文件需要 UTF-8 编码")?
            .trim_start_matches('\u{feff}')
            .to_string()
    } else {
        STANDARD.encode(bytes)
    };
    Ok(Some(Preview {
        id: id.into(),
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        path: path.to_string_lossy().into_owned(),
        kind: kind.into(),
        mime: mime.into(),
        content,
        version,
        size,
    }))
}

// The renderer receives opaque IDs, never an unrestricted file-reading command.
#[tauri::command]
pub async fn pick_preview(
    app: AppHandle,
    state: State<'_, Previews>,
) -> Result<Option<Preview>, String> {
    let selected = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("选择要预览的文件")
            .add_filter(
                "文档和媒体",
                &[
                    "md", "markdown", "txt", "tex", "latex", "png", "jpg", "jpeg", "gif", "webp",
                    "svg", "mp4", "m4v", "webm", "ogg", "ogv",
                ],
            )
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;
    let Some(selected) = selected else {
        return Ok(None);
    };
    let path = selected
        .into_path()
        .map_err(|e| e.to_string())?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let id = uuid::Uuid::new_v4().to_string();
    let read_path = path.clone();
    let read_id = id.clone();
    let result =
        tauri::async_runtime::spawn_blocking(move || read_preview(&read_id, &read_path, None))
            .await
            .map_err(|e| e.to_string())??;
    let mut files = state.0.lock().map_err(|_| "Preview lock unavailable")?;
    // Only one native preview is retained by this MVP.
    files.clear();
    files.insert(id, path);
    Ok(result)
}

#[tauri::command]
pub async fn refresh_preview(
    state: State<'_, Previews>,
    id: String,
    version: String,
) -> Result<Option<Preview>, String> {
    let path = state
        .0
        .lock()
        .map_err(|_| "Preview lock unavailable")?
        .get(&id)
        .cloned()
        .ok_or("预览已关闭")?;
    tauri::async_runtime::spawn_blocking(move || read_preview(&id, &path, Some(&version)))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn release_preview(state: State<'_, Previews>, id: String) -> Result<(), String> {
    state
        .0
        .lock()
        .map_err(|_| "Preview lock unavailable")?
        .remove(&id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn denies_html_and_executables() {
        assert!(classify(Path::new("example.html")).is_err());
        assert!(classify(Path::new("example.exe")).is_err());
        assert_eq!(classify(Path::new("FORMULA.TEX")).unwrap().0, "latex");
    }
    #[test]
    fn text_limits_and_refresh() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.md");
        std::fs::write(&path, "# 中文\n$$x^2$$").unwrap();
        let doc = read_preview("test", &path, None).unwrap().unwrap();
        assert!(doc.content.contains("中文"));
        assert!(read_preview("test", &path, Some(&doc.version))
            .unwrap()
            .is_none());
        File::create(&path)
            .unwrap()
            .set_len(TEXT_LIMIT + 1)
            .unwrap();
        assert!(read_preview("test", &path, None).is_err());
    }
    #[test]
    fn refresh_returns_changed_content() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.md");
        std::fs::write(&path, "first").unwrap();
        let first = read_preview("id", &path, None).unwrap().unwrap();
        std::fs::write(&path, "second version").unwrap();
        let second = read_preview("id", &path, Some(&first.version))
            .unwrap()
            .unwrap();
        assert_eq!(second.content, "second version");
        assert_ne!(first.version, second.version);
    }
    #[test]
    fn media_is_base64_and_has_a_separate_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("clip.webm");
        std::fs::write(&path, [0x1a, 0x45, 0xdf, 0xa3]).unwrap();
        let media = read_preview("id", &path, None).unwrap().unwrap();
        assert_eq!(media.kind, "video");
        assert_eq!(
            STANDARD.decode(media.content).unwrap(),
            [0x1a, 0x45, 0xdf, 0xa3]
        );
        File::create(&path)
            .unwrap()
            .set_len(MEDIA_LIMIT + 1)
            .unwrap();
        assert!(read_preview("id", &path, None).is_err());
    }
    #[test]
    fn invalid_utf8_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notes.md");
        std::fs::write(&path, [0xff, 0xfe]).unwrap();
        assert!(read_preview("id", &path, None).is_err());
    }
}

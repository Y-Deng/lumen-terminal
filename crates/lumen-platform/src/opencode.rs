//! Read-only OpenCode v2 API bridge, using its CLI for local service discovery/auth.
//! No screen scraping, prompts, permission approvals, or shell interpolation.
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub fn executable() -> Result<PathBuf, String> {
    if let Some(path) = std::env::var_os("LUMEN_OPENCODE_BIN").map(PathBuf::from) {
        return path
            .is_file()
            .then_some(path)
            .ok_or("LUMEN_OPENCODE_BIN is not a file".into());
    }
    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        let mut candidates = vec![dir.join(crate::paths::executable("opencode"))];
        if cfg!(windows) {
            candidates.push(dir.join("node_modules/@opencode/cli/bin/opencode.exe"));
        }
        if let Some(path) = candidates.into_iter().find(|p| p.is_file()) {
            return Ok(path);
        }
    }
    Err("未找到 OpenCode v2；请安装后重启 Lumen，或设置 LUMEN_OPENCODE_BIN".into())
}
pub fn read_api(path: &str, cwd: &Path) -> Result<serde_json::Value, String> {
    if !path.starts_with("/api/session") || path.contains(['\r', '\n']) {
        return Err("Invalid read-only route".into());
    }
    let mut command = Command::new(executable()?);
    command
        .args(["api", "get", path])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Ok(server) = std::env::var("LUMEN_OPENCODE_SERVER") {
        // An explicit test/user server is passed as one argument, never via a shell.
        command.args(["--server", &server]);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("OpenCode 启动失败：{e}"))?;
    let stdout = child.stdout.take().ok_or("Missing OpenCode stdout")?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout
            .take(2 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if start.elapsed() < Duration::from_secs(8) => {
                std::thread::sleep(Duration::from_millis(20))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break Err("OpenCode 读取超时；原 TUI 不受影响");
            }
        }
    };
    let bytes = reader
        .join()
        .map_err(|_| "OpenCode reader failed")?
        .map_err(|e| e.to_string())?;
    if !status?.success() {
        return Err("无法读取 OpenCode v2 会话；请先启动 opencode，检查版本/服务连接后重试".into());
    }
    if bytes.len() > 2 * 1024 * 1024 {
        return Err("OpenCode response exceeds 2 MiB".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "OpenCode 返回了非预期数据；当前适配 v2 API".into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub id: String,
    pub title: String,
}
impl std::fmt::Display for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} · {}",
            self.title,
            &self.id[self.id.len().saturating_sub(6)..]
        )
    }
}
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 160
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
fn items(value: &serde_json::Value) -> Option<&Vec<serde_json::Value>> {
    value
        .as_array()
        .or_else(|| value.get("data").and_then(|v| v.as_array()))
        .or_else(|| value.get("items").and_then(|v| v.as_array()))
        .or_else(|| value.get("messages").and_then(|v| v.as_array()))
}
pub fn sessions(value: &serde_json::Value) -> Result<Vec<Session>, String> {
    Ok(items(value)
        .ok_or("Unrecognized session list")?
        .iter()
        .take(30)
        .filter_map(|v| {
            let id = v.get("id")?.as_str()?;
            if !valid_id(id) {
                return None;
            }
            Some(Session {
                id: id.into(),
                title: v
                    .get("title")
                    .and_then(|t| t.as_str())
                    .unwrap_or("Untitled")
                    .chars()
                    .take(70)
                    .collect(),
            })
        })
        .collect())
}
/// Render only assistant-visible text, never hidden reasoning or tool payloads.
pub fn latest_reply(value: &serde_json::Value) -> Result<String, String> {
    let entries = items(value).ok_or("Unrecognized message list")?;
    // The caller requests order=desc, so the first nonempty assistant is newest.
    for v in entries {
        if v.get("type").and_then(|x| x.as_str()) != Some("assistant") {
            continue;
        }
        let mut text = String::new();
        for part in v
            .get("content")
            .and_then(|p| p.as_array())
            .into_iter()
            .flatten()
        {
            if part.get("type").and_then(|x| x.as_str()) == Some("text") {
                if let Some(t) = part.get("text").and_then(|t| t.as_str()) {
                    text.push_str(t)
                }
            }
        }
        if !text.trim().is_empty() {
            if text.len() > 64 * 1024 {
                return Err("回复超过 64 KiB 预览上限，请在 TUI 查看完整内容".into());
            }
            return Ok(text);
        }
    }
    Ok(String::new())
}
#[cfg(test)]
mod tests {
    #[test]
    fn replies_keep_spaces_math_and_ignore_reasoning() {
        let value = serde_json::json!({"data":[{"type":"assistant","content":[{"type":"reasoning","text":"private"},{"type":"text","text":"English words $x^2$"}]},{"type":"assistant","content":[{"type":"text","text":"older reply"}]}]});
        assert_eq!(super::latest_reply(&value).unwrap(), "English words $x^2$");
        assert!(!super::valid_id("../../delete"));
        assert!(
            super::sessions(&serde_json::json!({"items":[{"id":"ses_abc","title":"示例"}]}))
                .unwrap()
                .len()
                == 1
        );
    }
    #[test]
    #[ignore = "requires an explicitly isolated OpenCode v2 fixture server"]
    fn live_v2_read_only_preview() {
        let id = std::env::var("LUMEN_OPENCODE_TEST_SESSION").expect("isolated fixture required");
        assert!(super::valid_id(&id));
        let cwd = std::env::current_dir().unwrap();
        let sessions =
            super::sessions(&super::read_api("/api/session?limit=30&order=desc", &cwd).unwrap())
                .unwrap();
        assert!(sessions.iter().any(|s| s.id == id));
        let response = super::read_api(
            &format!("/api/session/{id}/message?limit=10&order=desc&type=assistant"),
            &cwd,
        )
        .unwrap();
        let text = super::latest_reply(&response).unwrap();
        assert_eq!(
            text.trim(),
            include_str!("../../../examples/opencode-preview.md").trim()
        );
    }
}

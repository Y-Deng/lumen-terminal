//! OpenCode v2 API bridge. The CLI owns service discovery and authentication.
//! Mutations are typed actions initiated by the native client, never inferred
//! from terminal output or model text. No shell interpolation or automatic grants.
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
    api("get", path, None, cwd)
}
fn api(
    method: &str,
    path: &str,
    body: Option<&serde_json::Value>,
    cwd: &Path,
) -> Result<serde_json::Value, String> {
    let mut command = Command::new(executable()?);
    command
        .args(["api", method, path])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(body) = body {
        let body = serde_json::to_string(body).map_err(|e| e.to_string())?;
        if body.encode_utf16().count() > 24000 {
            return Err("输入过长，请分为多条消息发送".into());
        }
        command.args(["--data", &body]);
    }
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
                break Err("OpenCode 请求超时；发送状态可能未确认，请先刷新。原输入已保留");
            }
        }
    };
    let bytes = reader
        .join()
        .map_err(|_| "OpenCode reader failed")?
        .map_err(|e| e.to_string())?;
    if !status?.success() {
        let detail = serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .and_then(|v| {
                v.get("message")
                    .and_then(|m| m.as_str())
                    .map(|s| s.chars().take(240).collect::<String>())
            })
            .unwrap_or_else(|| "请检查 OpenCode v2 服务、模型配置或会话状态后重试".into());
        return Err(format!("OpenCode 请求失败：{detail}"));
    }
    if bytes.len() > 2 * 1024 * 1024 {
        return Err("OpenCode response exceeds 2 MiB".into());
    }
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Ok(serde_json::Value::Null);
    }
    serde_json::from_slice(&bytes).map_err(|_| "OpenCode 返回了非预期数据；当前适配 v2 API".into())
}

#[derive(Clone, Debug)]
pub enum Action {
    Create {
        id: String,
        directory: PathBuf,
    },
    Prompt {
        session: String,
        id: String,
        text: String,
    },
    Interrupt {
        session: String,
    },
    Permission {
        session: String,
        id: String,
        allow: bool,
    },
    Form {
        session: String,
        id: String,
        answer: serde_json::Value,
    },
    Model {
        session: String,
        provider: String,
        model: String,
    },
    Agent {
        session: String,
        agent: String,
    },
}
impl Action {
    fn request(&self) -> Result<(String, serde_json::Value), String> {
        use serde_json::json;
        let check = |id: &str| {
            if valid_id(id) {
                Ok(id.to_string())
            } else {
                Err("Invalid identifier".to_string())
            }
        };
        Ok(match self {
            Self::Create { id, directory } => {
                check(id)?;
                if !directory.is_absolute() || !directory.is_dir() {
                    return Err("项目路径必须是现有的绝对目录".into());
                }
                (
                    "/api/session".into(),
                    json!({"id":id,"location":{"directory":directory}}),
                )
            }
            Self::Prompt { session, id, text } => {
                check(id)?;
                if text.trim().is_empty() || text.len() > 16 * 1024 {
                    return Err("消息需要为 1–16384 字节".into());
                }
                (
                    format!("/api/session/{}/prompt", check(session)?),
                    json!({"id":id,"text":text}),
                )
            }
            Self::Interrupt { session } => (
                format!("/api/session/{}/interrupt", check(session)?),
                json!({}),
            ),
            Self::Permission { session, id, allow } => (
                format!(
                    "/api/session/{}/permission/{}/reply",
                    check(session)?,
                    check(id)?
                ),
                json!({"decision":if *allow {"once"} else {"reject"}}),
            ),
            Self::Form {
                session,
                id,
                answer,
            } => (
                format!("/api/session/{}/form/{}/reply", check(session)?, check(id)?),
                json!({"answer":answer}),
            ),
            Self::Model {
                session,
                provider,
                model,
            } => (
                format!("/api/session/{}/model", check(session)?),
                json!({"model":{"providerID":provider,"id":model}}),
            ),
            Self::Agent { session, agent } => (
                format!("/api/session/{}/agent", check(session)?),
                json!({"agent":agent}),
            ),
        })
    }
}
pub fn act(action: &Action, cwd: &Path) -> Result<serde_json::Value, String> {
    let (path, body) = action.request()?;
    api("post", &path, Some(&body), cwd)
}
pub fn fresh_id(prefix: &str) -> String {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    format!(
        "{prefix}_lumen_{:x}_{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}
#[derive(Clone, Debug, PartialEq)]
pub struct ChatMessage {
    pub id: String,
    pub role: String,
    pub text: String,
    pub tools: Vec<String>,
}
pub fn messages(value: &serde_json::Value) -> Result<Vec<ChatMessage>, String> {
    let mut result = vec![];
    let mut total = 0;
    for v in items(value)
        .ok_or("Unrecognized messages")?
        .iter()
        .take(40)
        .rev()
    {
        let role = v["type"].as_str().unwrap_or("");
        if !matches!(role, "user" | "assistant") {
            continue;
        }
        let mut text = String::new();
        let mut tools = vec![];
        if role == "user" {
            text = v["text"].as_str().unwrap_or("").into()
        } else {
            for part in v["content"].as_array().into_iter().flatten() {
                match part["type"].as_str() {
                    Some("text") => text.push_str(part["text"].as_str().unwrap_or("")),
                    Some("tool") => tools.push(format!(
                        "{} · {}",
                        part["name"].as_str().unwrap_or("tool"),
                        part["state"]["status"].as_str().unwrap_or("执行中")
                    )),
                    _ => {}
                }
            }
            if let Some(error) = v.get("error").filter(|e| !e.is_null()) {
                tools.push(format!(
                    "生成失败：{}",
                    error["message"].as_str().unwrap_or("请检查模型配置")
                ))
            }
        }
        total += text.len();
        if text.len() > 64 * 1024 || total > 512 * 1024 {
            return Err("会话超出当前显示上限，请选择较新的会话".into());
        }
        result.push(ChatMessage {
            id: v["id"].as_str().unwrap_or("").into(),
            role: role.into(),
            text,
            tools,
        });
    }
    Ok(result)
}
#[derive(Clone, Debug)]
pub struct Permission {
    pub id: String,
    pub action: String,
    pub resources: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct Form {
    pub id: String,
    pub title: String,
    pub fields: Vec<serde_json::Value>,
}
pub struct Snapshot {
    pub messages: Vec<ChatMessage>,
    pub permissions: Vec<Permission>,
    pub forms: Vec<Form>,
    pub status: String,
}
pub fn snapshot(id: &str, cwd: &Path) -> Result<Snapshot, String> {
    if !valid_id(id) {
        return Err("Invalid session".into());
    }
    let info = read_api(&format!("/api/session/{id}"), cwd)?;
    let info = info.get("data").unwrap_or(&info);
    let busy =
        info["time"]["busy"].as_f64().unwrap_or(0.) > info["time"]["idle"].as_f64().unwrap_or(0.);
    let status = format!(
        "{} · {} / {} · {}",
        if busy { "生成中" } else { "就绪" },
        info["model"]["providerID"].as_str().unwrap_or("默认"),
        info["model"]["id"].as_str().unwrap_or("模型"),
        info["agent"].as_str().unwrap_or("默认代理")
    );
    let messages = messages(&read_api(
        &format!("/api/session/{id}/message?limit=40&order=desc"),
        cwd,
    )?)?;
    let p = read_api(&format!("/api/session/{id}/permission"), cwd)?;
    let permissions = items(&p)
        .ok_or("Invalid permissions")?
        .iter()
        .take(10)
        .filter_map(|p| {
            Some(Permission {
                id: p["id"].as_str()?.into(),
                action: p["action"].as_str()?.into(),
                resources: p["resources"]
                    .as_array()?
                    .iter()
                    .filter_map(|s| s.as_str().map(String::from))
                    .collect(),
            })
        })
        .collect();
    let f = read_api(&format!("/api/session/{id}/form"), cwd)?;
    let forms = items(&f)
        .ok_or("Invalid forms")?
        .iter()
        .take(5)
        .filter_map(|f| {
            Some(Form {
                id: f["id"].as_str()?.into(),
                title: f["title"].as_str()?.into(),
                fields: f["fields"].as_array()?.clone(),
            })
        })
        .collect();
    Ok(Snapshot {
        messages,
        permissions,
        forms,
        status,
    })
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
    use super::*;
    #[test]
    fn native_actions_validate_routes_and_never_grant_always() {
        assert!(Action::Prompt {
            session: "../bad".into(),
            id: "msg_x".into(),
            text: "hello".into()
        }
        .request()
        .is_err());
        let (_, body) = Action::Permission {
            session: "ses_x".into(),
            id: "per_x".into(),
            allow: true,
        }
        .request()
        .unwrap();
        assert_eq!(body["decision"], "once");
        let messages=messages(&serde_json::json!({"data":[{"id":"msg_b","type":"assistant","content":[{"type":"reasoning","text":"hidden"},{"type":"text","text":"A $x$ B"}]},{"id":"msg_a","type":"user","text":"hello"}]})).unwrap();
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[1].text, "A $x$ B");
    }
    #[test]
    #[ignore = "requires isolated v2 server configured with the local fixture provider, never a real model"]
    fn live_native_client() {
        let cwd = PathBuf::from(
            std::env::var_os("LUMEN_NATIVE_TEST_DIR").expect("isolated fixture project"),
        );
        assert!(cwd.ends_with("native-opencode-test/project"));
        assert_eq!(
            std::env::var("LUMEN_OPENCODE_SERVER").unwrap(),
            "http://127.0.0.1:41966"
        );
        let id = fresh_id("ses");
        let created = act(
            &Action::Create {
                id: id.clone(),
                directory: cwd.clone(),
            },
            &cwd,
        )
        .unwrap();
        assert_eq!(created["data"]["id"], id);
        act(
            &Action::Model {
                session: id.clone(),
                provider: "lumen-fixture".into(),
                model: "fixture".into(),
            },
            &cwd,
        )
        .unwrap();
        act(
            &Action::Agent {
                session: id.clone(),
                agent: "build".into(),
            },
            &cwd,
        )
        .unwrap();
        let configured = read_api(&format!("/api/session/{id}"), &cwd).unwrap();
        assert_eq!(
            configured["data"]["model"]["providerID"], "lumen-fixture",
            "refuse non-fixture model"
        );
        api("patch", &format!("/api/session/{id}"), Some(&serde_json::json!({"permissions":[{"action":"lumen_fixture","resource":"*","effect":"ask"}]})), &cwd).unwrap();
        let prompt = Action::Prompt {
            session: id.clone(),
            id: fresh_id("msg"),
            text: "__LUMEN_SLOW__ native acceptance".into(),
        };
        act(&prompt, &cwd).unwrap();
        act(&prompt, &cwd).unwrap();
        let deadline = Instant::now() + Duration::from_secs(45);
        let mut partial = false;
        loop {
            let s = snapshot(&id, &cwd).unwrap();
            assert_eq!(
                s.messages.iter().filter(|m| m.role == "user").count(),
                1,
                "duplicate prompt"
            );
            let answer = s
                .messages
                .iter()
                .rev()
                .find(|m| m.role == "assistant")
                .map(|m| m.text.as_str())
                .unwrap_or("");
            let expected = include_str!("../../../examples/opencode-preview.md");
            if answer.trim() == expected.trim() {
                break;
            }
            partial |= !answer.is_empty();
            assert!(Instant::now() < deadline, "reply timeout: {}", s.status);
            std::thread::sleep(Duration::from_millis(100));
        }
        println!("PASS: create, model/agent, send with idempotent retry, timeline and fixture streamed reply; partial_observed={partial}");
        // v2 list API may expose a text block only after it finishes. Record
        // this boundary instead of claiming token-level streaming support.
        std::fs::write(cwd.join("acceptance-session.txt"), &id).unwrap();
        let form=api("post",&format!("/api/session/{id}/form"),Some(&serde_json::json!({"title":"Fixture choice","fields":[{"key":"answer","type":"string","required":true,"options":[{"value":"yes","label":"Yes"}]}]})),&cwd).unwrap();
        let fid = form["data"]["id"].as_str().unwrap().to_string();
        assert!(snapshot(&id, &cwd)
            .unwrap()
            .forms
            .iter()
            .any(|f| f.id == fid));
        act(
            &Action::Form {
                session: id.clone(),
                id: fid.clone(),
                answer: serde_json::json!({"answer":"yes"}),
            },
            &cwd,
        )
        .unwrap();
        assert!(!snapshot(&id, &cwd)
            .unwrap()
            .forms
            .iter()
            .any(|f| f.id == fid));
        println!("PASS: real form question and explicit answer");
        let permission_id = fresh_id("per");
        let pid = permission_id.clone();
        let sid = id.clone();
        let directory = cwd.clone();
        let request = std::thread::spawn(move || {
            api(
                "post",
                &format!("/api/session/{sid}/permission"),
                Some(
                    &serde_json::json!({"id":pid,"action":"lumen_fixture","resources":["fixture-only"]}),
                ),
                &directory,
            )
        });
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let s = snapshot(&id, &cwd).unwrap();
            if s.permissions.iter().any(|p| p.id == permission_id) {
                break;
            }
            assert!(Instant::now() < deadline, "pending permission absent");
            std::thread::sleep(Duration::from_millis(100));
        }
        act(
            &Action::Permission {
                session: id.clone(),
                id: permission_id.clone(),
                allow: false,
            },
            &cwd,
        )
        .unwrap();
        assert_eq!(request.join().unwrap().unwrap()["data"]["effect"], "ask");
        assert!(!snapshot(&id, &cwd)
            .unwrap()
            .permissions
            .iter()
            .any(|p| p.id == permission_id));
        println!("PASS: pending permission remains pending until explicit rejection");
        act(
            &Action::Prompt {
                session: id.clone(),
                id: fresh_id("msg"),
                text: "__LUMEN_SLOW__".into(),
            },
            &cwd,
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(600));
        act(
            &Action::Interrupt {
                session: id.clone(),
            },
            &cwd,
        )
        .unwrap();
        println!("PASS: real session interrupt request");
        let stopped = read_api(&format!("/api/session/{id}"), &cwd).unwrap();
        assert!(
            stopped["data"]["time"]["idle"].as_f64().unwrap_or(0.)
                >= stopped["data"]["time"]["busy"].as_f64().unwrap_or(0.)
        );
        act(
            &Action::Prompt {
                session: id.clone(),
                id: fresh_id("msg"),
                text: "Final GUI fixture".into(),
            },
            &cwd,
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(45);
        loop {
            let s = snapshot(&id, &cwd).unwrap();
            if s.messages.last().is_some_and(|m| {
                m.role == "assistant"
                    && m.text.trim() == include_str!("../../../examples/opencode-preview.md").trim()
            }) {
                break;
            }
            assert!(Instant::now() < deadline, "final fixture timeout");
            std::thread::sleep(Duration::from_millis(100));
        }
    }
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

//! Process host. Only explicit local commands and the desktop's shortcut dispatcher
//! call this module. A terminal escape is never a process or editor request.
use crate::plugins::{self, Plugin};
use std::{
    env,
    ffi::OsString,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, String>;
fn describe(err: std::io::Error) -> String {
    err.to_string()
}

use crate::Policy;
use lumen_platform::nonce;

// One grant per foreground invocation, scoped to an existing pane and an
// unguessable session. This is a local protocol boundary, NOT an OS sandbox.
struct Grant(PathBuf);
impl Drop for Grant {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn authorize(cmd: &mut Command, plugin: &Plugin, session: &str) -> Result<Option<Grant>> {
    cmd.env_remove("LUMEN_PLUGIN_SESSION")
        .env_remove("LUMEN_PLUGIN_ORIGIN")
        .env_remove("LUMEN_PLUGIN_REQUEST_ORIGIN");
    if !plugin.permissions.iter().any(|p| {
        p.starts_with("editor.") || p == "events" || p == "workspace.read" || p == "display"
    }) {
        return Ok(None);
    }
    let (Some(media), Ok(scope)) = (
        env::var_os("LUMEN_MEDIA_DIR"),
        env::var("LUMEN_EDITOR_SCOPE"),
    ) else {
        return Ok(None);
    };
    let media = PathBuf::from(media);
    if !media.is_absolute() || !media.is_dir() {
        return Err("Missing plugin pane".into());
    }
    let origin = env::var_os("LUMEN_PLUGIN_REQUEST_ORIGIN").map(PathBuf::from);
    if origin
        .as_ref()
        .is_some_and(|p| p.parent() != media.parent() || !crate::navigation::is_editor(p))
        && plugin.permissions.iter().any(|p| p.starts_with("editor."))
        && plugin.pane != "current"
    {
        return Err("来源窗格没有活动的编辑器".into());
    }
    let origin = origin.filter(|p| p.parent() == media.parent() && crate::navigation::is_editor(p));
    let path = media.join(format!("plugin-{session}.json"));
    let grant = serde_json::json!({"v":1,"id":plugin.id,"scope":scope,"permissions":plugin.permissions,
        "origin":origin.as_ref().and_then(|p|p.file_name()?.to_str()),
        "pid":std::process::id(),"cwd":env::current_dir().map_err(describe)?});
    let file = fs::File::create_new(&path).map_err(describe)?;
    let guard = Grant(path);
    serde_json::to_writer(file, &grant).map_err(|e| e.to_string())?;
    cmd.env("LUMEN_PLUGIN_SESSION", session);
    if let Some(dir) = origin {
        cmd.env("LUMEN_PLUGIN_ORIGIN", dir);
    }
    Ok(Some(guard))
}
fn interpreter() -> Result<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    let candidates = env::var_os("LUMEN_PYTHON")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .into_iter()
        .chain(
            env::split_paths(&path)
                .filter(|p| p.is_absolute())
                .flat_map(|p| {
                    ["python3", "python"]
                        .map(move |name| p.join(lumen_platform::paths::executable(name)))
                }),
        );
    // uv installs versioned interpreters without necessarily adding them to
    // PATH. Prefer its stable minor-version links over Windows Store stubs.
    #[cfg(windows)]
    let candidates = candidates.chain(
        env::var_os("APPDATA")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .into_iter()
            .flat_map(|dir| {
                (10..=14).rev().map(move |minor| {
                    dir.join(format!(
                        "uv/python/cpython-3.{minor}-windows-x86_64-none/python.exe"
                    ))
                })
            }),
    );
    candidates
        .filter(|p| {
            !cfg!(windows)
                || !p
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("\\windowsapps\\")
        })
        .find(|p| p.is_file())
        .ok_or("需要 Python 3。请设置 LUMEN_PYTHON 为解释器绝对路径".into())
}
fn child(root: &Path, p: &Plugin, args: &[OsString], data: &Path) -> Result<Command> {
    let mut cmd = if p.entry.extension().is_some_and(|ext| ext == "py") {
        let mut c = Command::new(interpreter()?);
        c.args(["-B", "-s"])
            .arg(&p.entry)
            .env("PYTHONPATH", root.join("sdk"))
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8");
        c
    } else {
        Command::new(&p.entry)
    };
    // Never forward host-only credentials or a parent grant to a tool.
    for key in [
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "GIT_ASKPASS",
        "SSH_ASKPASS",
        "LUMEN_NAV_TOKEN",
    ] {
        cmd.env_remove(key);
    }
    cmd.args(&p.args)
        .args(args)
        .env("LUMEN_HOME", root)
        .env("LUMEN_PLUGIN_ID", &p.id)
        .env("LUMEN_PLUGIN_DATA", data)
        .env("LUMEN_PLUGIN_DIR", &p.dir)
        .env(
            "LUMEN_PLUGIN_SETTINGS",
            serde_json::to_string(&p.settings).map_err(|e| e.to_string())?,
        )
        .env("LUMEN_PLUGIN_PERMISSIONS", p.permissions.join(","));
    Ok(cmd)
}

fn owned(cmd: &mut Command) -> Result<i32> {
    let mut child = cmd.spawn().map_err(describe)?;
    #[cfg(windows)]
    let _job = lumen_platform::ProcessJob::attach_child(&child).map_err(|e| {
        let _ = child.kill();
        let _ = child.wait();
        format!("Plugin job: {e}")
    })?;
    child
        .wait()
        .map(|s| s.code().unwrap_or(1))
        .map_err(describe)
}

// Persist only the last result. Never log arguments, paths, settings, editor
// text or model output. Simultaneous instances race only to publish the latest.
fn record(id: &str, code: i32) -> std::io::Result<()> {
    let dir = plugins::subdir("last", None).map_err(std::io::Error::other)?;
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    write!(tmp, "{stamp} {code}")?;
    tmp.persist(dir.join(id))?;
    Ok(())
}
pub fn last_exit(id: &str) -> Option<i32> {
    let path = plugins::state_dir().ok()?.join("last").join(id);
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 64 {
        return None;
    }
    fs::read_to_string(path)
        .ok()?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}
pub fn run(
    policy: Policy,
    root: &Path,
    command: &str,
    expected: Option<&str>,
    args: &[OsString],
) -> Result<i32> {
    let (p, _lease) = plugins::resolve_leased(policy, root, command)?;
    let id = p.id.clone();
    if expected.is_some_and(|wanted| wanted != id) {
        return Err("插件注册已变更，请重新加载".into());
    }
    let data = plugins::subdir("data", Some(&id))?;
    let result = (|| {
        if p.is_gui() {
            if !args.is_empty() {
                return Err("GUI 插件不接受命令行参数".into());
            }
            return crate::gui::present(&crate::gui::load(&p.entry)?);
        }
        if env::var_os("LUMEN_GUI_ONLY").is_some_and(|v| v == "1") {
            return Err("当前 Lumen 仅允许受限 GUI 插件（LUMEN_GUI_ONLY=1）".into());
        }
        let mut cmd = child(root, &p, args, &data)?;
        let _grant = authorize(&mut cmd, &p, &nonce()?)?;
        owned(&mut cmd)
    })();
    let _ = record(&id, result.as_ref().copied().unwrap_or(-1));
    result
}
pub fn dispatch(policy: Policy, root: &Path, args: &[OsString]) -> Result<i32> {
    if args.len() == 1 && args[0] == "view" {
        return crate::gui::from_stdin();
    }
    if args.first().is_some_and(|a| a == "run") {
        let name = args
            .get(1)
            .and_then(|v| v.to_str())
            .ok_or("lumen plugin run COMMAND [ARGS...]")?;
        return run(policy, root, name, None, &args[2..]);
    }
    if args.is_empty() || args[0] == "help" || args[0] == "--help" {
        println!("lumen plugin list | doctor | inspect DIR | install DIR | update DIR\nlumen plugin enable | disable | rollback | remove ID\nlumen plugin grant|revoke ID CAPABILITY\nlumen plugin config ID [KEY VALUE]\nlumen plugin run COMMAND [ARGS...]\nGUI 插件只解释界面数据。进程插件具有当前用户的系统权限，仅安装可信代码。");
        return Ok(0);
    }
    let args = args
        .iter()
        .map(|s| s.to_str().map(str::to_owned).ok_or("Invalid Unicode"))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    println!("{}", plugins::manage(policy, root, &args)?);
    if args[0] == "doctor" {
        for p in plugins::list(policy, root)? {
            if let Some(code) = last_exit(&p.id) {
                println!("{} last exit {code}", p.id)
            }
        }
    }
    Ok(0)
}
pub fn cli_if_requested(policy: Policy) {
    if env::args_os().nth(1).is_none_or(|arg| arg != "plugin") {
        return;
    }
    let result = env::current_exe().map_err(describe).and_then(|exe| {
        let root = exe
            .parent()
            .and_then(Path::parent)
            .ok_or("Expected a bin directory")?;
        dispatch(policy, root, &env::args_os().skip(2).collect::<Vec<_>>())
    });
    finish(result)
}
pub fn finish(result: Result<i32>) -> ! {
    match result {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("Lumen plugin: {e}");
            std::process::exit(1)
        }
    }
}

/// Prepare the same checked launcher as the CLI; ID is checked again at
/// activation time in case the shortcut's registry snapshot was stale.
pub fn pane(
    root: &Path,
    id: &str,
    command: &str,
    origin: Option<&Path>,
) -> lumen_platform::session::Program<'static> {
    lumen_platform::session::Program::Child {
        executable: lumen_platform::paths::tool(root, "lumen-plugin"),
        args: vec!["--pane".into(), id.into(), command.into()],
        environment: origin
            .into_iter()
            .map(|dir| ("LUMEN_PLUGIN_REQUEST_ORIGIN".into(), dir.into()))
            .collect(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invocation_ids_are_separate_and_fit_the_editor_protocol() {
        let ids = (0..256)
            .map(|_| nonce().unwrap())
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), 256);
        assert!(ids.iter().all(|s| s.len() == 32
            && s.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())));
    }
}

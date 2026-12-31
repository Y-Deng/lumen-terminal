//! The only parser for built-in and user manifests. A failed descriptor never
//! registers a command, even if the rest of its package is usable.
use super::{package, Config, Plugin};
use semver::{Version, VersionReq};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::OnceLock,
};

// Only the manifests shipped with this build can register automatically.
// A local update has a separate approval and digest in the user registry.
pub(super) const BUNDLED: &[(&str, &[u8])] = &[
    #[cfg(windows)]
    (
        "yazi",
        include_bytes!("../../../../extensions/yazi/plugin.json"),
    ),
    #[cfg(windows)]
    (
        "lcode",
        include_bytes!("../../../../extensions/lcode/plugin.json"),
    ),
    #[cfg(unix)]
    (
        "yazi",
        include_bytes!("../../../../extensions/yazi/plugin.unix.json"),
    ),
];

const CAPABILITIES: &[&str] = &[
    "editor.selection",
    "editor.write",
    "editor.open",
    "workspace.read",
    "display",
    "window.float",
    "window.split",
    "events",
    "network",
    "process",
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    id: String,
    name: String,
    version: String,
    api: u32,
    min_host: Option<String>,
    #[serde(default)]
    platforms: Vec<String>,
    command: String,
    entry: String,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    permissions: Vec<String>,
    #[serde(default)]
    dependencies: Config,
    #[serde(default)]
    settings: Config,
    #[serde(default)]
    resources: Vec<String>,
    keybinding: Option<String>,
    pane: Option<String>,
}

pub(super) fn id_ok(id: &str) -> bool {
    id.len() <= 64
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"-.".contains(&c))
        && !id.contains("..")
        && package::segment(id)
}

pub(super) fn check_setting(key: &str, value: &str) -> Result<(), String> {
    if key.is_empty()
        || key.len() > 64
        || !key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        || value.len() > 4096
        || value.contains(char::is_control)
    {
        return Err("无效的设置项或内容过长".into());
    }
    Ok(())
}

fn host() -> &'static Version {
    static HOST: OnceLock<Version> = OnceLock::new();
    HOST.get_or_init(|| {
        let meta: serde_json::Value =
            serde_json::from_str(include_str!("../../../../package.json")).unwrap();
        Version::parse(meta["version"].as_str().unwrap()).expect("Lumen version")
    })
}

pub(super) fn load(dir: &Path, bundled: bool) -> Result<(Plugin, String), String> {
    package::directory(dir)?;
    let (m, digest): (Manifest, _) = package::json(&dir.join("plugin.json"), 65536)?;
    if bundled
        && !BUNDLED
            .iter()
            .any(|(id, bytes)| *id == m.id && digest == format!("{:x}", Sha256::digest(bytes)))
    {
        return Err("插件清单与此版本的官方清单不匹配，请使用安装程序修复".into());
    }
    let command = &m.command;
    if !id_ok(&m.id)
        || m.id == "registry.writer"
        || m.name.trim().is_empty()
        || m.name.len() > 128
        || m.name.contains(char::is_control)
    {
        return Err("插件 ID 或名称无效".into());
    }
    if !id_ok(command)
        || command.contains('.')
        || matches!(
            command.as_str(),
            "lumen"
                | "lumen-media"
                | "lumen-preview"
                | "lumen-rich"
                | "nvim"
                | "opencode"
                | "powershell"
                | "pwsh"
                | "cmd"
        )
        || (command != &m.id
            && (matches!(command.as_str(), "yazi" | "lcode")
                || matches!(m.id.as_str(), "yazi" | "lcode")))
    {
        return Err("插件命令无效或已保留".into());
    }
    if m.api != 1 {
        return Err(format!("不兼容的插件 API {}，当前支持 1", m.api));
    }
    if Version::parse(&m.version).is_err() || m.version.len() > 96 {
        return Err("插件版本必须符合 SemVer".into());
    }
    if let Some(version) = &m.min_host {
        let min = Version::parse(version).map_err(|e| e.to_string())?;
        if min.cmp_precedence(host()).is_gt() {
            return Err(format!("需要 Lumen {min} 或以上版本"));
        }
    }
    if !m.platforms.is_empty() && !m.platforms.iter().any(|os| os == std::env::consts::OS) {
        return Err(format!("插件不支持 {}", std::env::consts::OS));
    }
    if m.args.len() > 128 || m.args.iter().any(|a| a.contains('\0')) {
        return Err("插件参数无效".into());
    }
    let mut seen = BTreeSet::new();
    for permission in &m.permissions {
        if !CAPABILITIES.contains(&permission.as_str()) || !seen.insert(permission.as_str()) {
            return Err(format!("未知或重复的能力声明 {permission:?}"));
        }
    }
    if seen.contains("events") && !seen.contains("workspace.read") {
        return Err("events 还需要 workspace.read".into());
    }
    let pane = m.pane.unwrap_or_else(|| "current".into());
    match pane.as_str() {
        "current" => (),
        "float" if m.permissions.iter().any(|p| p == "window.float") => (),
        "right" | "down" if m.permissions.iter().any(|p| p == "window.split") => (),
        _ => return Err("窗格类型无效或未声明对应的 window.float / window.split 权限".into()),
    }
    if let Some(key) = m.keybinding.as_deref() {
        let letter = key.strip_prefix("alt+shift+").unwrap_or_default();
        if letter.len() != 1
            || !letter.as_bytes()[0].is_ascii_lowercase()
            || "nfdzhjkl".contains(letter)
        {
            return Err("快捷键无效或与 Lumen 冲突，请选择 alt+shift+小写字母".into());
        }
    }
    if m.dependencies.len() > 64 || m.resources.len() > 128 {
        return Err("插件依赖或资源声明过多".into());
    }
    for (id, req) in &m.dependencies {
        if !id_ok(id) || id == &m.id || VersionReq::parse(req).is_err() {
            return Err(format!("无效的插件依赖 {id:?}"));
        }
    }
    for (key, value) in &m.settings {
        check_setting(key, value)?;
    }
    let entry = package::asset(dir, &m.entry)?;
    for resource in &m.resources {
        package::asset(dir, resource)?;
    }
    #[cfg(windows)]
    if !matches!(
        entry.extension().and_then(|x| x.to_str()),
        Some("exe" | "py")
    ) {
        return Err("Windows 插件入口应为 .exe 或 .py 文件".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if entry.extension().is_none_or(|x| x != "py")
            && entry
                .metadata()
                .map_err(|e| e.to_string())?
                .permissions()
                .mode()
                & 0o111
                == 0
        {
            return Err("插件入口缺少执行权限".into());
        }
    }
    Ok((
        Plugin {
            id: m.id,
            name: m.name,
            version: m.version,
            command: m.command,
            entry,
            dir: dir.to_owned(),
            args: m.args,
            keybinding: m.keybinding,
            pane,
            permissions: m.permissions,
            dependencies: m.dependencies,
            settings: m.settings,
            enabled: true,
            error: None,
            bundled,
        },
        digest,
    ))
}

// Only valid, enabled packages own commands or shortcuts. Treat *all*
// contenders as ambiguous instead of using directory iteration order.
pub(super) fn resolve(items: &mut BTreeMap<String, Plugin>) {
    let mut registrations: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for p in items.values().filter(|p| p.enabled && p.error.is_none()) {
        for key in std::iter::once(&p.command).chain(p.keybinding.iter()) {
            registrations.entry(key).or_default().push(&p.id);
        }
    }
    let mut rejected = BTreeMap::new();
    for (key, ids) in registrations.into_iter().filter(|(_, ids)| ids.len() > 1) {
        for id in ids {
            rejected.insert(id.to_owned(), format!("命令或快捷键冲突 {key}"));
        }
    }
    for (id, error) in rejected {
        items.get_mut(&id).unwrap().error = Some(error);
    }
    // Topological pass: each dependency edge is checked once. Propagate
    // failures to consumers without recursive walks or repeatedly parsing
    // the same requirement for a long reverse-ordered chain.
    let mut ready = Vec::new();
    let mut pending = BTreeMap::new();
    let mut users = BTreeMap::<&str, Vec<&str>>::new();
    let mut failures = BTreeMap::new();
    for p in items.values().filter(|p| p.enabled && p.error.is_none()) {
        let id = p.id.as_str();
        let mut count = 0;
        for (name, req) in &p.dependencies {
            let Some(target) = items.get(name).filter(|d| d.enabled && d.error.is_none()) else {
                failures.insert(id.to_owned(), format!("依赖不可用 {name} {req}"));
                continue;
            };
            // load() has already checked the SemVer syntax of both fields.
            if !VersionReq::parse(req)
                .unwrap()
                .matches(&Version::parse(&target.version).unwrap())
            {
                failures.insert(id.to_owned(), format!("依赖版本不符 {name} {req}"));
                continue;
            }
            count += 1;
            users.entry(name).or_default().push(id);
        }
        if count == 0 {
            ready.push(id);
        } else {
            pending.insert(id, count);
        }
    }
    while let Some(id) = ready.pop() {
        for &user in users.get(id).into_iter().flatten() {
            let count = pending.get_mut(user).unwrap();
            *count -= 1;
            if failures.contains_key(id) {
                failures.insert(user.to_owned(), format!("依赖不可用 {id}"));
            }
            if *count == 0 {
                ready.push(user);
            }
        }
    }
    for (id, count) in pending {
        if count > 0 {
            failures.insert(id.to_owned(), "依赖链中存在循环".into());
        }
    }
    for (id, error) in failures {
        items.get_mut(&id).unwrap().error = Some(error);
    }
}

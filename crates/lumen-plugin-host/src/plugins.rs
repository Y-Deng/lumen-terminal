//! Local, trusted, process-based extensions. These calls may touch disk and
//! belong on a worker or in the CLI. Ordinary input and drawing need no IPC.
//!
//! One atomic registry file selects immutable package revisions. A single
//! writer serializes changes across windows; long-lived invocation leases
//! protect only the executing package. OS locks are released even on crashes.
mod manifest;
mod package;
#[cfg(test)]
mod tests;

use crate::Policy;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};
use tempfile::{NamedTempFile, TempDir};

type Config = BTreeMap<String, String>;
type Denials = BTreeMap<String, BTreeSet<String>>;
pub fn brokered(name: &str) -> bool {
    matches!(
        name,
        "display"
            | "events"
            | "workspace.read"
            | "editor.selection"
            | "editor.open"
            | "editor.write"
    )
}
impl Plugin {
    pub fn is_gui(&self) -> bool {
        self.entry
            .file_name()
            .and_then(|v| v.to_str())
            .is_some_and(|v| v.ends_with(".gui.json"))
    }
}
type Catalog = BTreeMap<String, Plugin>;
const LIMIT: usize = 256;
const MAX_STATE: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub struct Plugin {
    pub id: String,
    pub name: String,
    pub version: String,
    pub command: String,
    pub entry: PathBuf,
    pub dir: PathBuf,
    pub args: Vec<String>,
    pub keybinding: Option<String>,
    pub pane: String,
    pub permissions: Vec<String>,
    pub revoked: BTreeSet<String>,
    pub settings: Config,
    pub enabled: bool,
    pub error: Option<String>,
    pub dependencies: Config,
    pub bundled: bool,
}

#[derive(Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Revision {
    #[default]
    Bundled,
    Local {
        files: String,
        manifest: String,
    },
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record {
    revision: Revision,
    previous: Option<Revision>,
    disabled: bool,
    removed: bool,
    settings: Config,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Registry {
    format: u32,
    entries: BTreeMap<String, Record>,
}

pub fn state_dir() -> Result<PathBuf, String> {
    let dir = match std::env::var_os("LUMEN_PLUGIN_STATE").filter(|v| !v.is_empty()) {
        Some(value) => PathBuf::from(value),
        None => lumen_platform::paths::state_home()?.join("plugins-v1"),
    };
    if !dir.is_absolute()
        || dir
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("插件状态目录必须是绝对路径".into());
    }
    Ok(dir)
}

pub(crate) fn subdir(area: &str, id: Option<&str>) -> Result<PathBuf, String> {
    if !matches!(area, "data" | "last") || id.is_some_and(|s| !manifest::id_ok(s)) {
        return Err("插件数据路径无效".into());
    }
    let mut path = state_dir()?;
    package::ensure(&path)?;
    for component in std::iter::once(area).chain(id) {
        path.push(component);
        package::ensure(&path)?;
    }
    Ok(path)
}

struct Store<'a> {
    policy: Policy,
    root: &'a Path,
    home: PathBuf,
}

// A fork can briefly duplicate the locked file before the child calls exec.
// On Unix closing only our handle would leave the lock alive until the last
// duplicate closes. Explicitly end this lease when the owner leaves scope.
#[cfg(unix)]
#[derive(Debug)]
pub struct Lease(File);

#[cfg(unix)]
impl Drop for Lease {
    fn drop(&mut self) {
        let _ = File::unlock(&self.0);
    }
}

#[cfg(not(unix))]
pub type Lease = File;

fn lock(dir: &Path, id: &str, shared: bool) -> Result<Lease, String> {
    if !manifest::id_ok(id) {
        return Err("无效的插件 ID".into());
    }
    package::ensure(dir)?;
    let locks = dir.join("locks");
    package::ensure(&locks)?;
    let path = locks.join(format!("{id}.lock"));
    if package::exists(&path)? {
        package::asset(&locks, &format!("{id}.lock"))?;
    }
    let file = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|e| e.to_string())?;
    if shared {
        file.try_lock_shared()
    } else {
        file.try_lock()
    }
    .map_err(|_| format!("{id} 正在使用或更新中，请先退出后重试"))?;
    #[cfg(unix)]
    let file = Lease(file);
    Ok(file)
}

/// Hold this lease until the child exits. Resolve the command again after
/// acquiring it, since the initial GUI or CLI snapshot may be stale.
pub fn lease(id: &str) -> Result<Lease, String> {
    lock(&state_dir()?, id, true)
}

/// Resolve and lease from one consistent snapshot. Keep the file open until
/// the plugin exits. Independent launches can read the same snapshot in parallel.
pub fn resolve_leased(policy: Policy, root: &Path, name: &str) -> Result<(Plugin, Lease), String> {
    Store {
        policy,
        root,
        home: state_dir()?,
    }
    .resolve_leased(name)
}

pub fn list(policy: Policy, root: &Path) -> Result<Vec<Plugin>, String> {
    let store = Store {
        policy,
        root,
        home: state_dir()?,
    };
    Ok(store.catalog(&store.load()?, None)?.into_values().collect())
}

/// Installer payloads that were removed for this profile. Keep them out of
/// list() so a launcher never resolves a tombstoned command.
pub fn restorable(policy: Policy, root: &Path) -> Result<Vec<Plugin>, String> {
    Store {
        policy,
        root,
        home: state_dir()?,
    }
    .restorable()
}

pub fn manage(policy: Policy, root: &Path, args: &[String]) -> Result<String, String> {
    Store {
        policy,
        root,
        home: state_dir()?,
    }
    .manage(args)
}

fn summary(p: &Plugin) -> String {
    format!(
        "{} {} ({}) · API 1 · 命令 {} · 权限 [{}] · 依赖 {:?}。{}",
        p.name,
        p.version,
        p.id,
        p.command,
        p.permissions.join(", "),
        p.dependencies,
        if p.is_gui() {
            "受限 GUI，仅解释界面数据。"
        } else {
            "本地进程没有沙箱，仅安装可信插件。"
        }
    )
}

/// Pin both the displayed descriptor and the entire directory while waiting
/// for confirmation. Pass the resulting arguments unchanged to manage().
/// Like other management operations this must run off the GUI thread.
pub fn prepare_install(policy: Policy, args: &mut Vec<String>) -> Result<String, String> {
    let [op, path] = args.as_slice() else {
        return Err("需要安装或更新操作和本地插件目录".into());
    };
    let dir = Path::new(path);
    if !matches!(op.as_str(), "install" | "update") || !dir.is_absolute() {
        return Err("请指定本地插件目录的绝对路径".into());
    }
    let (p, manifest) = manifest::load(policy, dir, false)?;
    let files = package::digest(dir)?;
    args.push(format!("{manifest}:{files}"));
    Ok(summary(&p))
}

impl Store<'_> {
    fn resolve_leased(&self, name: &str) -> Result<(Plugin, Lease), String> {
        // Same lock order as manage(): registry first, then package. Release
        // the registry as soon as the selected revision cannot be replaced.
        let registry = lock(&self.home, "registry.writer", true)?;
        let mut owner = None;
        let mut disabled = None;
        for p in self
            .catalog(&self.load()?, None)?
            .into_values()
            .filter(|p| p.command == name)
        {
            if !p.enabled {
                disabled.get_or_insert(p.id);
            } else if owner.replace(p).is_some() {
                return Err(format!("命令冲突 {name}"));
            }
        }
        let Some(p) = owner else {
            if let Some(id) = disabled {
                return Err(format!("插件已禁用。运行 lumen plugin enable {id}"));
            }
            return Err(format!("未安装插件命令 {name:?}。请查看 lumen plugin list"));
        };
        if let Some(reason) = p.error.as_ref() {
            return Err(reason.clone());
        }
        let mut p = p;
        p.permissions.retain(|cap| {
            !(p.revoked.contains(cap) || cap == "events" && p.revoked.contains("workspace.read"))
        });
        let lease = lock(&self.home, &p.id, true)?;
        drop(registry);
        Ok((p, lease))
    }

    // Sidecar keeps the v1 registry readable to older applications. Denials
    // follow an ID across upgrade, rollback and reinstall, like preferences.
    fn denials(&self) -> Result<Denials, String> {
        let path = self.home.join("blocked.json");
        if !package::exists(&path)? {
            return Ok(Denials::new());
        }
        let (rules, _): (Denials, _) = package::json(&path, MAX_STATE)?;
        if rules
            .iter()
            .any(|(id, set)| !manifest::id_ok(id) || set.iter().any(|cap| !brokered(cap)))
        {
            return Err("权限记录无效，拒绝加载".into());
        }
        Ok(rules)
    }
    fn change_permission(&self, op: &str, p: &Plugin, cap: &str) -> Result<String, String> {
        if p.is_gui() || !brokered(cap) || !p.permissions.iter().any(|v| v == cap) {
            return Err("只能更改已声明的进程插件宿主接口权限".into());
        }
        let mut rules = self.denials()?;
        let blocked = rules.entry(p.id.clone()).or_default();
        if op == "revoke" {
            blocked.insert(cap.into());
        } else {
            blocked.remove(cap);
        }
        if blocked.is_empty() {
            rules.remove(&p.id);
        }
        let bytes = serde_json::to_vec(&rules).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_STATE {
            return Err("权限记录已满".into());
        }
        let mut tmp = NamedTempFile::new_in(&self.home).map_err(|e| e.to_string())?;
        tmp.write_all(&bytes)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        tmp.persist(self.home.join("blocked.json"))
            .map_err(|e| e.to_string())?;
        Ok(format!("{op} {} {cap} 完成", p.id))
    }

    fn load(&self) -> Result<Registry, String> {
        if package::exists(&self.home)? {
            package::directory(&self.home)?;
        }
        let path = self.home.join("registry.json");
        if !package::exists(&path)? {
            return Ok(Registry {
                format: 1,
                entries: BTreeMap::new(),
            });
        }
        let (registry, _): (Registry, _) = package::json(&path, MAX_STATE)?;
        let valid = |r: &Revision| match r {
            Revision::Bundled => true,
            Revision::Local { files, manifest } => [files, manifest].iter().all(|s| {
                s.len() == 64
                    && s.bytes()
                        .all(|v| v.is_ascii_hexdigit() && !v.is_ascii_uppercase())
            }),
        };
        if registry.format != 1 || registry.entries.len() > LIMIT {
            return Err("插件注册表格式或大小无效".into());
        }
        for (id, r) in &registry.entries {
            if !manifest::id_ok(id)
                || !valid(&r.revision)
                || !r.previous.as_ref().is_none_or(valid)
                || r.previous.as_ref() == Some(&r.revision)
            {
                return Err("无效的插件注册表记录".into());
            }
            for (k, v) in &r.settings {
                manifest::check_setting(k, v)?;
            }
        }
        Ok(registry)
    }

    fn prepare_save(&self, registry: &Registry) -> Result<NamedTempFile, String> {
        let bytes = serde_json::to_vec(registry).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_STATE || registry.entries.len() > LIMIT {
            return Err("插件注册表已满".into());
        }
        let mut tmp = NamedTempFile::new_in(&self.home).map_err(|e| e.to_string())?;
        tmp.write_all(&bytes)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        Ok(tmp)
    }

    fn restorable(&self) -> Result<Vec<Plugin>, String> {
        let mut registry = self.load()?;
        let mut removed = BTreeSet::new();
        for (id, record) in &mut registry.entries {
            if record.removed {
                record.removed = false;
                removed.insert(id.clone());
            }
        }
        if removed.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self
            .catalog(&registry, None)?
            .into_values()
            .filter(|p| p.bundled && removed.contains(&p.id))
            .map(|mut p| {
                p.enabled = false;
                p
            })
            .collect())
    }

    fn revision_dir(&self, id: &str, revision: &Revision) -> Result<PathBuf, String> {
        let Revision::Local { files, .. } = revision else {
            return Ok(self.root.join("extensions").join(id));
        };
        let packages = self.home.join("packages");
        if package::exists(&packages)? {
            package::directory(&packages)?;
        }
        let bucket = packages.join(id);
        if package::exists(&bucket)? {
            package::directory(&bucket)?;
        }
        Ok(bucket.join(files))
    }

    fn catalog(&self, registry: &Registry, staged: Option<&Plugin>) -> Result<Catalog, String> {
        let mut ids = BTreeSet::new();
        let extensions = self.root.join("extensions");
        if package::exists(&extensions)? {
            package::directory(&extensions)?;
            for &(id, _) in self.policy.bundled {
                let dir = extensions.join(id);
                if package::directory(&dir).is_ok() && package::exists(&dir.join("plugin.json"))? {
                    ids.insert(id.to_owned());
                }
            }
        }
        for (id, record) in &registry.entries {
            if record.removed {
                ids.remove(id);
            } else if record.revision != Revision::Bundled {
                ids.insert(id.clone());
            }
        }
        if ids.len() > LIMIT {
            return Err("超出插件数量限制".into());
        }
        let mut blocked = self.denials()?;
        let mut items = Catalog::new();
        for id in ids {
            let record = registry.entries.get(&id);
            let revision = record.map_or(&Revision::Bundled, |r| &r.revision);
            let bundled = *revision == Revision::Bundled;
            let read = || {
                let p = if let Some(p) = staged.filter(|p| p.id == id) {
                    p.clone()
                } else {
                    let (p, hash) =
                        manifest::load(self.policy, &self.revision_dir(&id, revision)?, bundled)?;
                    if matches!(revision,Revision::Local{manifest,..} if hash!=*manifest) {
                        return Err("授权时的清单已改变，请检查本地包".into());
                    }
                    p
                };
                if p.id != id {
                    return Err("目录名与插件 ID 不一致".into());
                }
                Ok(p)
            };
            let mut plugin = read().unwrap_or_else(|error| Plugin {
                id: id.clone(),
                name: id.clone(),
                error: Some(error),
                bundled,
                ..Plugin::default()
            });
            if !plugin.is_gui() {
                plugin.revoked = blocked.remove(&id).unwrap_or_default();
            }
            plugin.enabled = record.is_none_or(|r| !r.disabled);
            if let Some(r) = record {
                for (key, value) in &mut plugin.settings {
                    if let Some(v) = r.settings.get(key) {
                        value.clone_from(v);
                    }
                }
            }
            items.insert(id, plugin);
        }
        manifest::resolve(&mut items);
        Ok(items)
    }

    fn scan(&self, doctor: bool) -> Result<String, String> {
        let registry = self.load()?;
        let catalog = self.catalog(&registry, None)?;
        let mut lines = Vec::new();
        let mut failed = false;
        for (id, mut p) in catalog {
            if doctor && !p.bundled && p.error.is_none() {
                if let Revision::Local { files, .. } = &registry.entries[&id].revision {
                    p.error = package::verify(&p.dir, files).err();
                }
            }
            if !p.revoked.is_empty() {
                lines.push(format!("{id} 已撤销 {:?}", p.revoked));
            }
            failed |= p.error.is_some();
            let status = if !p.enabled {
                "已禁用"
            } else if p.error.is_some() {
                "不可用"
            } else {
                "已启用"
            };
            lines.push(format!(
                "{id} {}  {status}  {}  {}  {}",
                p.version,
                if p.is_gui() {
                    "GUI"
                } else if p.bundled {
                    "安装程序"
                } else {
                    "本地"
                },
                p.command,
                p.error.unwrap_or_default()
            ));
        }
        let output = if lines.is_empty() {
            "尚未安装可选插件".into()
        } else {
            lines.join("\n")
        };
        if doctor && failed {
            Err(output)
        } else {
            Ok(output)
        }
    }

    fn manage(&self, args: &[String]) -> Result<String, String> {
        let op = args.first().map(String::as_str).unwrap_or("list");
        let rest = args.get(1..).unwrap_or_default();
        if matches!(op, "list" | "doctor") && rest.is_empty() {
            return self.scan(op == "doctor");
        }
        let Some(arg) = rest.first() else {
            return Err("用法: lumen plugin list | doctor | install <目录或内置 ID> | update <目录> | inspect <目录> | enable/disable/rollback/remove <ID> | config <ID> [键 值]".into());
        };
        let confirmation = match (op, rest) {
            ("install" | "update", [path, token]) if Path::new(path).is_absolute() => Some(token),
            ("grant" | "revoke", [_, _]) => None,
            ("grant" | "revoke", _) => {
                return Err("用法: lumen plugin grant|revoke ID CAPABILITY".into())
            }
            ("config", [_, _, _]) | (_, [_]) => None,
            _ => {
                return Err("命令参数数量无效".into());
            }
        };
        if op == "inspect" {
            let (p, _) = manifest::load(self.policy, Path::new(arg), false)?;
            if p.is_gui() {
                crate::gui::load(&p.entry)?;
            }
            return Ok(summary(&p));
        }
        let source = Path::new(arg);
        // A bare ID always means the installer catalog. A working directory
        // with a matching name must not shadow an installer ID.
        let local = op == "update" || (op == "install" && !manifest::id_ok(arg));
        let (id, approval) = if local {
            let (p, hash) = manifest::load(self.policy, source, false)?;
            (p.id, Some(hash))
        } else {
            (arg.clone(), None)
        };
        if !manifest::id_ok(&id) {
            return Err("无效的插件 ID".into());
        }
        let _writer = lock(&self.home, "registry.writer", false)?;
        let mut registry = self.load()?;
        let before = self.catalog(&registry, None)?;
        let current = before.get(&id);
        if !matches!(op, "install" | "update") && current.is_none() {
            return Err(format!("插件未安装 {id}"));
        }
        if op == "config" && rest.len() == 1 {
            return serde_json::to_string(&current.unwrap().settings).map_err(|e| e.to_string());
        }
        let _exclusive = lock(&self.home, &id, false)?;
        if matches!(op, "grant" | "revoke") {
            return self.change_permission(op, current.unwrap(), &rest[1]);
        }
        let old = registry.entries.get(&id).cloned().unwrap_or_default();
        let mut next = old.clone();
        let mut staging = None;
        match op {
            "install" | "update" if local => {
                if op == "install" && current.is_some() {
                    return Err("插件已安装，请用 update <目录> 更新".into());
                }
                if op == "update" && current.is_none() {
                    return Err("请先用 install <目录> 安装插件".into());
                }
                let manifest = approval.as_deref().unwrap();
                let package = self.stage(source, &id, manifest)?;
                if confirmation
                    .is_some_and(|token| token != &format!("{manifest}:{}", package.digest))
                {
                    return Err("确认期间插件目录已改变，请重新检查并确认".into());
                }
                if let Some(p) = current {
                    let installed = Version::parse(&p.version).map_err(|e| e.to_string())?;
                    let new = Version::parse(&package.plugin.version).map_err(|e| e.to_string())?;
                    if !new.cmp_precedence(&installed).is_gt() {
                        return Err("升级版本必须更高，降级请使用 rollback".into());
                    }
                }
                next.previous = current.map(|_| old.revision.clone());
                next.revision = Revision::Local {
                    files: package.digest.clone(),
                    manifest: approval.unwrap(),
                };
                next.removed = false;
                staging = Some(package);
            }
            "install" => {
                if current.is_some() {
                    return Err("已安装，请用 enable 启用".into());
                }
                next.revision = Revision::Bundled;
                next.removed = false;
                next.disabled = false;
            }
            "rollback" => {
                next.revision = old.previous.clone().ok_or("没有可回滚的版本")?;
                next.previous = Some(old.revision.clone());
                if let Revision::Local { files, .. } = &next.revision {
                    package::verify(&self.revision_dir(&id, &next.revision)?, files)?;
                }
            }
            "enable" | "disable" => next.disabled = op == "disable",
            "remove" => {
                next.removed = true;
                next.disabled = false;
                next.revision = Revision::Bundled;
                next.previous = None;
            }
            "config" => {
                let key = &rest[1];
                let value = &rest[2];
                manifest::check_setting(key, value)?;
                if !current.unwrap().settings.contains_key(key) {
                    return Err("未声明该设置".into());
                }
                next.settings.insert(key.clone(), value.clone());
            }
            _ => return Err("未知的插件管理命令".into()),
        }
        let builtin = self.root.join("extensions").join(&id);
        let has_builtin = self.policy.bundled.iter().any(|(name, _)| *name == id)
            && package::directory(&builtin).is_ok()
            && builtin.join("plugin.json").is_file();
        if next.removed && !has_builtin && next.settings.is_empty() {
            registry.entries.remove(&id);
        } else {
            registry.entries.insert(id.clone(), next.clone());
        }
        let after = self.catalog(&registry, staging.as_ref().map(|s| &s.plugin))?;
        if !matches!(op, "remove" | "disable") {
            let plugin = after
                .get(&id)
                .ok_or("未找到官方插件，请重新运行安装程序选装，或指定可信本地目录")?;
            if matches!(op, "update" | "rollback")
                && current.is_some_and(|old| {
                    old.is_gui() != plugin.is_gui()
                        || plugin
                            .permissions
                            .iter()
                            .any(|k| !old.permissions.contains(k))
                })
            {
                return Err(
                    "禁止更新或回退时切换运行类型或扩大权限。请审查后卸载，再明确安装。".into(),
                );
            }
            if let Some(error) = &plugin.error {
                return Err(error.clone());
            }
        }
        // A transaction must not break another healthy, enabled registration.
        for other in before
            .values()
            .filter(|p| p.id != id && p.enabled && p.error.is_none())
        {
            if let Some(err) = after.get(&other.id).and_then(|p| p.error.as_ref()) {
                return Err(format!("操作会影响 {}: {err}", other.id));
            }
        }
        let mut cleanup = Vec::new();
        for revision in std::iter::once(&old.revision).chain(old.previous.as_ref()) {
            let Revision::Local { files, .. } = revision else {
                continue;
            };
            if revision != &next.revision && next.previous.as_ref() != Some(revision) {
                let path = self.revision_dir(&id, revision)?;
                if package::exists(&path)? {
                    cleanup.push(package::verify(&path, files)?);
                }
            }
        }
        let tmp = self.prepare_save(&registry)?;
        if let Some(s) = staging {
            s.publish()?;
        }
        tmp.persist(self.home.join("registry.json"))
            .map_err(|e| e.to_string())?;
        for plan in cleanup {
            if let Err(e) = plan.execute() {
                return Ok(format!("{op} {id} 已生效，但未清理完整，请检查 {e}"));
            }
        }
        if op == "remove" && has_builtin {
            return Ok(format!(
                "{id} 已从当前用户卸载。安装程序管理的文件可重新运行安装程序取消勾选后移除。"
            ));
        }
        Ok(format!("{op} {id} 完成"))
    }

    fn stage(&self, source: &Path, id: &str, approval: &str) -> Result<Staged, String> {
        let packages = self.home.join("packages");
        package::ensure(&packages)?;
        let bucket = packages.join(id);
        package::ensure(&bucket)?;
        if fs::canonicalize(&bucket)
            .map_err(|e| e.to_string())?
            .starts_with(fs::canonicalize(source).map_err(|e| e.to_string())?)
        {
            return Err("插件目录不能包含 Lumen 的包存储".into());
        }
        let temp = tempfile::Builder::new()
            .prefix(".stage-")
            .tempdir_in(&bucket)
            .map_err(|e| e.to_string())?;
        let digest = package::copy(source, temp.path())?;
        let (plugin, hash) = manifest::load(self.policy, temp.path(), false)?;
        if plugin.is_gui() {
            crate::gui::load(&plugin.entry)?;
        }
        if plugin.id != id || hash != approval {
            return Err("安装来源已改变".into());
        }
        Ok(Staged {
            temp,
            destination: bucket.join(&digest),
            digest,
            plugin,
        })
    }
}

struct Staged {
    temp: TempDir,
    destination: PathBuf,
    digest: String,
    plugin: Plugin,
}

impl Staged {
    fn publish(self) -> Result<(), String> {
        if package::exists(&self.destination)? {
            package::verify(&self.destination, &self.digest)?;
        } else {
            fs::rename(self.temp.path(), &self.destination).map_err(|e| e.to_string())?;
            let _ = self.temp.keep();
        }
        Ok(())
    }
}

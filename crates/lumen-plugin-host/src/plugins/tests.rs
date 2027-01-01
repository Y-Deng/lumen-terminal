const DEMO:&[u8]=br#"{"id":"demo","command":"demo","name":"Demo","version":"1.0.0","api":1,"entry":"bin/tool.py","resources":["test"]}"#;
const POLICY: Policy = Policy {
    host_version: "0.1.0-alpha.20",
    bundled: &[(
        "demo",
        "fb34682ea112723933f7e4ea1f44517a84c88cf317a211fdc426482bceaf3cd9",
    )],
    reserved: &["reserved"],
    aliases: &["demo"],
};

use super::*;
use serde_json::{json, Value};

fn fixture(scratch: &TempDir) -> Store<'_> {
    Store {
        policy: POLICY,
        root: scratch.path(),
        home: scratch.path().join("user"),
    }
}

fn manifest(id: &str, version: &str) -> Value {
    json!({"id":id,"version":version,"api":1,"name":"计算器",
        "entry":"bin/tool.py","command":id,"args":["/mode","x"],
        "settings":{"mode":"plot"},"resources":["data.txt"]})
}

fn package(path: &Path, manifest: &Value) -> String {
    fs::create_dir_all(path.join("bin")).unwrap();
    fs::write(path.join("plugin.json"), manifest.to_string()).unwrap();
    fs::write(path.join("data.txt"), "π").unwrap();
    fs::write(path.join("bin/tool.py"), "print(2 + 3)").unwrap();
    path.to_str().unwrap().to_owned()
}

fn official(store: &Store<'_>, id: &str) -> PathBuf {
    assert_eq!(id, "demo");
    let bytes = DEMO;
    let descriptor: Value = serde_json::from_slice(bytes).unwrap();
    let dir = store.root.join("extensions").join(id);
    for file in
        std::iter::once(&descriptor["entry"]).chain(descriptor["resources"].as_array().unwrap())
    {
        let path = dir.join(file.as_str().unwrap());
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "fixture").unwrap();
        #[cfg(unix)]
        if file == &descriptor["entry"] {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        }
    }
    fs::write(dir.join("plugin.json"), bytes).unwrap();
    dir
}

impl Store<'_> {
    fn run(&self, args: &[&str]) -> Result<String, String> {
        self.manage(&args.iter().map(|&s| s.to_owned()).collect::<Vec<_>>())
    }
    fn snapshot(&self) -> Catalog {
        self.catalog(&self.load().unwrap(), None).unwrap()
    }
}

#[test]
fn standalone_package_upgrades_rollback_and_uninstall_preserve_source_and_data() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    assert!(store.snapshot().is_empty());
    assert!(!store.home.exists());
    let source = scratch.path().join("来源");
    let path = package(&source, &manifest("calc", "1.0.0"));
    assert!(store.run(&["inspect", &path]).unwrap().contains("calc"));
    store.run(&["install", &path]).unwrap();
    let first = store.snapshot()["calc"].clone();
    assert_eq!(first.entry, first.dir.join("bin/tool.py"));
    assert_ne!(first.dir, source);
    assert!(!first.bundled && first.enabled);
    assert!(store.run(&["install", &path]).is_err());
    assert!(store.run(&["config", "calc", "unknown", "abc"]).is_err());
    store.run(&["config", "calc", "mode", "table"]).unwrap();
    assert_eq!(
        store.run(&["config", "calc"]).unwrap(),
        r#"{"mode":"table"}"#
    );
    store.run(&["disable", "calc"]).unwrap();
    assert!(!store.snapshot()["calc"].enabled);
    store.run(&["enable", "calc"]).unwrap();
    let data = store.home.join("data/calc");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join("notes"), "user").unwrap();
    for invalid in ["0.9.9", "1.0.0+metadata", "not-semver"] {
        package(&source, &manifest("calc", invalid));
        assert!(store.run(&["update", &path]).is_err());
        assert_eq!(store.snapshot()["calc"].dir, first.dir);
    }
    package(&source, &manifest("calc", "1.0.1"));
    store.run(&["update", &path]).unwrap();
    let second = store.snapshot()["calc"].clone();
    assert!(first.entry.exists());
    assert_eq!(second.settings["mode"], "table");
    assert_eq!(second.version, "1.0.1");
    store.run(&["rollback", "calc"]).unwrap();
    assert_eq!(store.snapshot()["calc"].dir, first.dir);
    store.run(&["rollback", "calc"]).unwrap();
    package(&source, &manifest("calc", "1.1.0"));
    store.run(&["update", &path]).unwrap();
    assert!(!first.entry.exists());
    let third = store.snapshot()["calc"].clone();
    assert_eq!(third.version, "1.1.0");
    store.run(&["doctor"]).unwrap();
    store.run(&["remove", "calc"]).unwrap();
    assert!(store.snapshot().is_empty());
    assert!(!third.dir.exists() && !second.dir.exists());
    assert!(source.join("bin/tool.py").exists());
    assert_eq!(fs::read_to_string(data.join("notes")).unwrap(), "user");
    store.run(&["install", &path]).unwrap();
    assert_eq!(store.snapshot()["calc"].settings["mode"], "table");
}

#[test]
fn bundled_overlay_and_reinstall_leave_installer_tree_unchanged() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    official(&store, "demo");
    let initial = store.snapshot()["demo"].clone();
    assert!(initial.bundled && initial.error.is_none());
    let patch = package(&scratch.path().join("local"), &manifest("demo", "999.0.0"));
    store.run(&["update", &patch]).unwrap();
    assert!(!store.snapshot()["demo"].bundled);
    store.run(&["rollback", "demo"]).unwrap();
    assert!(store.snapshot()["demo"].bundled);
    store.run(&["remove", "demo"]).unwrap();
    assert!(store.snapshot().is_empty() && initial.entry.exists());
    let restored = store.restorable().unwrap();
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].id, "demo");
    assert!(!restored[0].enabled && restored[0].bundled && restored[0].error.is_none());
    store.run(&["install", "demo"]).unwrap();
    assert!(store.snapshot()["demo"].bundled);
    assert!(store.restorable().unwrap().is_empty());
    assert!(store.run(&["install", "absent"]).is_err());
}

#[test]
fn gui_confirmation_binds_permissions_entry_and_undeclared_files() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let source = scratch.path().join("local");
    let original = manifest("calc", "1.0.0");
    let path = package(&source, &original);
    let mut request = vec!["install".to_owned(), path.clone()];
    assert!(prepare_install(POLICY, &mut request)
        .unwrap()
        .contains("calc"));
    let mut altered = original.clone();
    altered["permissions"] = json!(["editor.write"]);
    package(&source, &altered);
    assert!(store.manage(&request).is_err());
    package(&source, &original);
    fs::write(source.join("bin/tool.py"), "print(100)").unwrap();
    assert!(store.manage(&request).is_err());
    assert!(store.snapshot().is_empty());
    package(&source, &original);
    store.manage(&request).unwrap();
    package(&source, &manifest("calc", "1.2.0"));
    let mut request = vec!["update".to_owned(), path];
    prepare_install(POLICY, &mut request).unwrap();
    fs::write(source.join("other.txt"), "new").unwrap();
    assert!(store.manage(&request).is_err());
    assert_eq!(store.snapshot()["calc"].version, "1.0.0");
    request.truncate(2);
    prepare_install(POLICY, &mut request).unwrap();
    store.manage(&request).unwrap();
    assert_eq!(store.snapshot()["calc"].version, "1.2.0");
}

#[test]
fn malformed_manifest_diagnostics_cannot_emit_terminal_controls() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let mut m = manifest("calc", "1.0.0");
    m["unexpected\u{1b}[31m\nfield"] = json!(true);
    let path = package(&scratch.path().join("local"), &m);
    let error = store.run(&["inspect", &path]).unwrap_err();
    assert!(!error.contains(char::is_control));
}

#[test]
fn only_pinned_official_descriptors_auto_register() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let extensions = store.root.join("extensions");
    fs::create_dir(&extensions).unwrap();
    let mut m = manifest("foreign", "1.0.0");
    m["keybinding"] = json!("alt+shift+m");
    let source = package(&extensions.join("foreign"), &m);
    assert!(store.snapshot().is_empty());
    assert!(store.run(&["install", "foreign"]).is_err());
    assert!(store.resolve_leased("foreign").is_err());
    store.run(&["install", &source]).unwrap();
    assert!(!store.snapshot()["foreign"].bundled);
    store.run(&["remove", "foreign"]).unwrap();
    assert!(store.restorable().unwrap().is_empty());
    assert!(store.snapshot().is_empty());
    for &(id, _) in POLICY.bundled {
        let dir = official(&store, id);
        let trusted = store.resolve_leased(id).unwrap().0;
        assert!(trusted.bundled);
        let path = dir.join("plugin.json");
        let mut changed: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        changed["permissions"] = json!(["editor.write"]);
        changed["keybinding"] = json!("alt+shift+m");
        fs::write(path, changed.to_string()).unwrap();
        let bad = store.snapshot()[id].clone();
        assert!(bad.error.is_some() && bad.command.is_empty());
        assert!(bad.permissions.is_empty() && bad.keybinding.is_none());
        assert!(store.resolve_leased(id).is_err());
        assert!(store.run(&["doctor"]).is_err());
        official(&store, id);
        store.run(&["doctor"]).unwrap();
    }
}

#[test]
fn command_and_shortcut_conflicts_fail_without_disabling_existing_owner() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let source = scratch.path().join("local");
    let mut one = manifest("one", "1.0.0");
    one["keybinding"] = json!("alt+shift+m");
    let path = package(&source, &one);
    store.run(&["install", &path]).unwrap();
    for (key, value) in [
        ("command", "one"),
        ("command", "reserved"),
        ("keybinding", "alt+shift+m"),
        ("keybinding", "alt+shift+n"),
    ] {
        let mut two = manifest("two", "1.0.0");
        two[key] = json!(value);
        package(&source, &two);
        assert!(store.run(&["install", &path]).is_err());
        assert_eq!(store.snapshot().len(), 1);
        assert!(store.snapshot()["one"].error.is_none());
    }
}

#[test]
fn missing_or_incompatible_dependencies_do_not_break_enabled_plugins() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let src = scratch.path().join("local");
    let mut consumer = manifest("cons", "1.0.0");
    consumer["dependencies"] = json!({"base":"^1"});
    let path = package(&src, &consumer);
    assert!(store.run(&["install", &path]).is_err());
    package(&src, &manifest("base", "1.0.0"));
    store.run(&["install", &path]).unwrap();
    package(&src, &consumer);
    store.run(&["install", &path]).unwrap();
    for op in ["remove", "disable"] {
        assert!(store.run(&[op, "base"]).is_err());
    }
    package(&src, &manifest("base", "2.0.0"));
    assert!(store.run(&["update", &path]).is_err());
    assert_eq!(store.snapshot()["base"].version, "1.0.0");
    store.run(&["disable", "cons"]).unwrap();
    store.run(&["update", &path]).unwrap();
    assert!(store.run(&["enable", "cons"]).is_err());
    store.run(&["rollback", "base"]).unwrap();
    store.run(&["enable", "cons"]).unwrap();
}

#[test]
fn cyclic_dependencies_and_bad_manifest_do_not_poison_independent_commands() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    // Simulate an inconsistent registry from an older host. Normal management
    // transactions reject these dependencies before publication.
    let mut registry = store.load().unwrap();
    let source = store.root.join("local");
    for (name, dep) in [("a", "b"), ("b", "c"), ("c", "a"), ("consumer", "b")] {
        let mut m = manifest(name, "1.0.0");
        m["dependencies"] = json!({dep:"^1"});
        package(&source, &m);
        let (_, manifest) = manifest::load(POLICY, &source, false).unwrap();
        let staged = store.stage(&source, name, &manifest).unwrap();
        let revision = Revision::Local {
            files: staged.digest.clone(),
            manifest,
        };
        staged.publish().unwrap();
        registry.entries.insert(
            name.to_owned(),
            Record {
                revision,
                ..Default::default()
            },
        );
    }
    store
        .prepare_save(&registry)
        .unwrap()
        .persist(store.home.join("registry.json"))
        .unwrap();
    let path = package(&source, &manifest("standalone", "1.0.0"));
    store.run(&["install", &path]).unwrap();
    package(
        &store.root.join("extensions/demo"),
        &manifest("demo", "1.0.0"),
    );
    let list = store.snapshot();
    assert_eq!(list.len(), 6);
    assert!(list["standalone"].error.is_none());
    assert!(list["demo"].error.is_some());
    assert!(list["a"].error.as_ref().unwrap().contains("循环"));
    assert!(list["consumer"].error.is_some());
    assert!(store.run(&["doctor"]).is_err());
}

#[test]
fn invalid_api_platform_permission_or_entry_cannot_be_registered() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let source = scratch.path().join("local");
    for (key, value) in [
        ("id", json!("../outside")),
        ("api", json!(2)),
        ("min_host", json!("999.0.0")),
        ("entry", json!("../bin/tool.py")),
        ("entry", json!("bin/tool.py:evil")),
        ("platforms", json!(["unknown"])),
        ("permissions", json!(["shell.inject"])),
        ("resources", json!(["missing.txt"])),
        ("permission", json!(["network"])),
        ("pane", json!("float")),
        ("dependencies", json!({"calc":"*"})),
    ] {
        let mut m = manifest("calc", "1.0.0");
        m[key] = value;
        let path = package(&source, &m);
        assert!(store.run(&["install", &path]).is_err(), "{key}");
    }
    let path = package(&source, &manifest("calc", "1.0.0"));
    fs::write(source.join("plugin.json"), " ".repeat(65537)).unwrap();
    assert!(store.run(&["install", &path]).is_err());
    assert!(store.snapshot().is_empty());
}

#[cfg(unix)]
#[test]
fn dropping_registry_lock_does_not_wait_for_inherited_descriptors() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    for shared in [false, true] {
        let owner = lock(&store.home, "registry.writer", shared).unwrap();
        let inherited = owner.0.try_clone().unwrap();
        assert!(lock(&store.home, "registry.writer", false).is_err());
        drop(owner);
        let writer = lock(&store.home, "registry.writer", false).unwrap();
        drop(inherited);
        assert!(lock(&store.home, "registry.writer", true).is_err());
        drop(writer);
    }
}

#[test]
fn leases_and_writer_contention_never_force_close_running_plugins() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let path = package(&scratch.path().join("local"), &manifest("calc", "1.0.0"));
    let writer = lock(&store.home, "registry.writer", false).unwrap();
    assert!(store.run(&["install", &path]).is_err());
    drop(writer);
    store.run(&["install", &path]).unwrap();
    let writer = lock(&store.home, "registry.writer", false).unwrap();
    assert!(store.resolve_leased("calc").is_err());
    drop(writer);
    let (active, lease1) = store.resolve_leased("calc").unwrap();
    let (_, lease2) = store.resolve_leased("calc").unwrap();
    assert_eq!(active.id, "calc");
    // The registry lock must already be released, even with two instances.
    let other = package(&scratch.path().join("other"), &manifest("other", "1.0.0"));
    store.run(&["install", &other]).unwrap();
    assert!(store.run(&["remove", "calc"]).is_err());
    drop(lease1);
    assert!(store.run(&["disable", "calc"]).is_err());
    drop(lease2);
    store.run(&["remove", "calc"]).unwrap();
}

#[test]
fn lease_prefers_enabled_registration_and_rejects_conflicts() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let source = scratch.path().join("local");
    for id in ["a", "b"] {
        let mut m = manifest(id, "1.0.0");
        m["command"] = json!("calculator");
        let path = package(&source, &m);
        store.run(&["install", &path]).unwrap();
        if id == "a" {
            store.run(&["disable", "a"]).unwrap();
            assert!(store
                .resolve_leased("calculator")
                .unwrap_err()
                .contains("enable a"));
        }
    }
    assert_eq!(store.resolve_leased("calculator").unwrap().0.id, "b");
    let mut broken = store.load().unwrap();
    broken.entries.get_mut("a").unwrap().disabled = false;
    store
        .prepare_save(&broken)
        .unwrap()
        .persist(store.home.join("registry.json"))
        .unwrap();
    assert!(store
        .resolve_leased("calculator")
        .unwrap_err()
        .contains("冲突"));
}

#[test]
fn unexpected_files_or_modified_managed_contents_survive_removal() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let path = package(&scratch.path().join("local"), &manifest("calc", "1.0.0"));
    store.run(&["install", &path]).unwrap();
    let p = store.snapshot()["calc"].clone();
    fs::write(&p.entry, "custom edit").unwrap();
    assert!(store.run(&["doctor"]).is_err());
    assert!(store.run(&["remove", "calc"]).is_err());
    assert_eq!(fs::read_to_string(&p.entry).unwrap(), "custom edit");
    fs::write(&p.entry, "print(2 + 3)").unwrap();
    fs::write(p.dir.join("notes.txt"), "keep me").unwrap();
    assert!(store.run(&["remove", "calc"]).is_err());
    assert!(p.dir.join("notes.txt").exists());
}

#[test]
fn identifier_and_path_properties() {
    for special in [
        "/", "\\", ":", "?", "*", "<", ">", "|", "\r", "\n", "\0", " ", "..",
    ] {
        for pos in 0..=4 {
            let mut value = String::from("calc");
            value.insert_str(pos, special);
            assert!(!manifest::id_ok(&value));
        }
    }
    for invalid in [
        "CON", "aux.txt", "lpt1", "NUL.conf", ".ssh", "COM¹.pl", "AUX .py", "file.",
    ] {
        assert!(!package::segment(invalid));
    }
    for c in b'a'..=b'z' {
        let id = format!("test.{}-1", c as char);
        assert!(manifest::id_ok(&id));
    }
}

#[test]
fn package_can_not_silently_add_permissions_or_change_entry() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let original = manifest("calc", "1.0.0");
    let path = package(&scratch.path().join("src"), &original);
    store.run(&["install", &path]).unwrap();
    let dir = store.snapshot()["calc"].dir.clone();
    let mut changed = original.clone();
    changed["permissions"] = json!(["editor.selection", "editor.write"]);
    package(&dir, &changed);
    let bad = store.snapshot()["calc"].clone();
    assert!(bad.error.is_some() && bad.command.is_empty() && bad.permissions.is_empty());
    assert!(store.run(&["doctor"]).is_err());
    assert!(store.run(&["enable", "calc"]).is_err());
    package(&dir, &original);
    store.run(&["doctor"]).unwrap();
}

#[test]
fn damaged_registry_cannot_traverse_its_store() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let path = package(&scratch.path().join("src"), &manifest("calc", "1.0.0"));
    store.run(&["install", &path]).unwrap();
    let file = store.home.join("registry.json");
    let mut registry: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    registry["entries"]["calc"]["revision"]["local"]["files"] = json!("../../src");
    fs::write(&file, registry.to_string()).unwrap();
    assert!(store.run(&["remove", "calc"]).is_err());
    assert_eq!(fs::read_to_string(&file).unwrap(), registry.to_string());
    assert!(scratch.path().join("src/bin/tool.py").is_file());
}

#[test]
fn every_three_plugin_dependency_graph_matches_transitive_closure() {
    // All directed graphs without self-edges, including every possible
    // combination of disabled roots. A consumer must fail exactly when a
    // reachable node is disabled or belongs to a cycle.
    for edges in 0..64 {
        for disabled in 0..8 {
            let mut items = Catalog::new();
            let mut paths = [[false; 3]; 3];
            for (i, row) in paths.iter_mut().enumerate() {
                let id = format!("p{i}");
                let mut p = Plugin {
                    id: id.clone(),
                    command: id.clone(),
                    enabled: disabled & (1 << i) == 0,
                    version: "1.0.0".into(),
                    ..Plugin::default()
                };
                for k in 0..2 {
                    let j = (i + k + 1) % 3;
                    if edges & (1 << (2 * i + k)) != 0 {
                        row[j] = true;
                        p.dependencies.insert(format!("p{j}"), "^1".into());
                    }
                }
                items.insert(id, p);
            }
            manifest::resolve(&mut items);
            for k in 0..3 {
                let via = paths[k];
                for row in &mut paths {
                    if row[k] {
                        for (edge, reachable) in row.iter_mut().zip(via) {
                            *edge |= reachable;
                        }
                    }
                }
            }
            for (i, row) in paths.iter().enumerate() {
                let plugin = &items[&format!("p{i}")];
                let broken = row
                    .iter()
                    .enumerate()
                    .any(|(j, &reaches)| reaches && (paths[j][j] || disabled & (1 << j) != 0));
                assert_eq!(
                    plugin.error.is_some(),
                    plugin.enabled && broken,
                    "edges={edges} disabled={disabled} id={i}"
                );
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn symlinked_package_file_is_rejected() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let src = store.root.join("source");
    let path = package(&src, &manifest("calc", "1.0.0"));
    let outside = store.root.join("outside.txt");
    fs::write(&outside, "private").unwrap();
    std::os::unix::fs::symlink(&outside, src.join("link")).unwrap();
    assert!(store.run(&["install", &path]).is_err());
    assert!(store.snapshot().is_empty());
}

#[cfg(unix)]
#[test]
fn unix_native_entry_requires_and_preserves_execute_permission() {
    use std::os::unix::fs::PermissionsExt;

    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    let src = store.root.join("source");
    let mut m = manifest("native", "1.0.0");
    m["entry"] = json!("bin/tool");
    let path = package(&src, &m);
    let entry = src.join("bin/tool");
    fs::write(&entry, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&entry, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(store.run(&["install", &path]).is_err());
    fs::set_permissions(&entry, fs::Permissions::from_mode(0o755)).unwrap();
    store.run(&["install", &path]).unwrap();
    let mode = store.snapshot()["native"]
        .entry
        .metadata()
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o700);
    store.run(&["doctor"]).unwrap();
}

#[test]
fn empty_distribution_has_no_ambient_trust_and_accepts_explicit_local_packages() {
    let scratch = tempfile::tempdir().unwrap();
    let mut store = fixture(&scratch);
    let dir = official(&store, "demo");
    store.policy = Policy::empty(POLICY.host_version);
    assert!(store.snapshot().is_empty());
    assert!(store.resolve_leased("demo").is_err());
    assert!(store.run(&["install", "demo"]).is_err());
    store.run(&["install", dir.to_str().unwrap()]).unwrap();
    assert!(!store.resolve_leased("demo").unwrap().0.bundled);
    store.run(&["remove", "demo"]).unwrap();
    assert!(store.snapshot().is_empty());
    assert!(store.restorable().unwrap().is_empty());
}

#[test]
fn aliases_cannot_be_taken_over_by_another_package() {
    let scratch = tempfile::tempdir().unwrap();
    let store = fixture(&scratch);
    for (id, cmd) in [
        ("foreign", "demo"),
        ("demo", "foreign"),
        ("foreign", "reserved"),
    ] {
        let mut m = manifest(id, "1.0.0");
        m["command"] = json!(cmd);
        let path = package(&store.root.join("local"), &m);
        assert!(store.run(&["install", &path]).is_err());
    }
    assert!(store.snapshot().is_empty());
}

#[test]
fn gui_never_runs_a_process_or_expands_authority() {
    let tmp = tempfile::tempdir().unwrap();
    let s = fixture(&tmp);
    let dir = tmp.path().join("sample");
    let mut m = json!({"id":"dashboard","command":"board","name":"Board","entry":"page.gui.json","version":"1.0.0","api":1,"permissions":["display"]});
    let path = package(&dir, &m);
    let write = |body: Value| {
        fs::write(
            dir.join("page.gui.json"),
            json!({"v":1,"title":"测量","pages":[{"name":"数据","body":body}]}).to_string(),
        )
        .unwrap()
    };
    for invalid in [
        json!([{"type":"button","label":"go","action":"process"}]),
        json!([{"type":"text","value":"ok","onClick":"shell"}]),
        json!([{"type":"table","columns":["a"],"rows":[["b","c"]]}]),
        json!([{"type":"image","png":"file:///etc/test"}]),
        json!([{"type":"input","placeholder":"1"},{"type":"input","placeholder":"2"}]),
    ] {
        write(invalid);
        assert!(s.run(&["install", &path]).is_err());
    }
    write(json!([{"type":"text","value":"安全"}]));
    for forbidden in [
        "process",
        "network",
        "editor.open",
        "workspace.read",
        "events",
    ] {
        m["permissions"] = json!(["display", forbidden]);
        package(&dir, &m);
        assert!(s.run(&["install", &path]).is_err());
    }
    m["permissions"] = json!(["display"]);
    package(&dir, &m);
    s.run(&["install", &path]).unwrap();
    m["version"] = json!("2.0.0");
    m["entry"] = json!("bin/tool.py");
    package(&dir, &m);
    assert!(s.run(&["update", &path]).is_err());
    let (p, _l) = s.resolve_leased("board").unwrap();
    assert!(p.is_gui());
    assert_eq!(p.version, "1.0.0");
}

#[test]
fn user_can_narrow_but_never_expand_a_process_grant() {
    let tmp = tempfile::tempdir().unwrap();
    let s = fixture(&tmp);
    let dir = tmp.path().join("sample");
    let mut m = manifest("sample", "1.0.0");
    m["permissions"] = json!(["editor.selection", "events", "workspace.read", "display"]);
    let path = package(&dir, &m);
    s.run(&["install", &path]).unwrap();
    assert!(s.run(&["grant", "sample", "editor.write"]).is_err());
    assert!(s.run(&["revoke", "sample"]).is_err());
    assert!(s.run(&["revoke", "sample", "network"]).is_err());
    s.run(&["revoke", "sample", "workspace.read"]).unwrap();
    s.run(&["revoke", "sample", "editor.selection"]).unwrap();
    let (p, lease) = s.resolve_leased("sample").unwrap();
    assert_eq!(p.permissions, ["display"]);
    assert!(s.run(&["grant", "sample", "editor.selection"]).is_err());
    drop(lease);
    m["version"] = json!("2.0.0");
    package(&dir, &m);
    s.run(&["update", &path]).unwrap();
    assert_eq!(
        s.resolve_leased("sample").unwrap().0.permissions,
        ["display"]
    );
    s.run(&["rollback", "sample"]).unwrap();
    s.run(&["grant", "sample", "workspace.read"]).unwrap();
    assert_eq!(
        s.resolve_leased("sample").unwrap().0.permissions,
        ["events", "workspace.read", "display"]
    );
    fs::write(s.home.join("blocked.json"), "invalid").unwrap();
    assert!(s.resolve_leased("sample").is_err());
}

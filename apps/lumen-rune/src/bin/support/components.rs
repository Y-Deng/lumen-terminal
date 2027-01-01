use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path},
};

#[derive(Deserialize)]
struct Catalog {
    version: String,
    components: BTreeMap<String, Part>,
}
#[derive(Deserialize)]
struct Part {
    label: String,
    required: bool,
    files: BTreeMap<String, u64>,
}

fn intact(root: &Path, name: &str, size: u64) -> bool {
    !name.is_empty()
        && Path::new(name)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
        && fs::metadata(root.join(name)).is_ok_and(|m| m.is_file() && m.len() == size)
}

pub fn handle(exe: &Path) -> Result<bool, String> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let first = args.first().and_then(|s| s.to_str()).unwrap_or("");
    if matches!(first, "--version" | "-V") {
        println!("Lumen {}", env!("CARGO_PKG_VERSION"));
        return Ok(true);
    }
    if matches!(first, "help" | "-h" | "--help" | "") {
        println!(
            "  lumen component list             查看已安装组件\n  lumen doctor                     检查组件文件与大小"
        );
    }
    if !matches!(first, "component" | "doctor") {
        return Ok(false);
    }
    if first == "component" && (args.len() != 2 || args[1] != "list") {
        return Err("用法：lumen component list。请重新运行 Lumen 安装程序增删或修复组件。".into());
    }
    let root = exe
        .parent()
        .and_then(Path::parent)
        .ok_or("Missing install directory")?;
    let catalog: Catalog =
        serde_json::from_slice(&fs::read(root.join("components.json")).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if catalog.version != env!("CARGO_PKG_VERSION") || !catalog.components.contains_key("core") {
        return Err("组件清单版本不匹配，请重装 Lumen".into());
    }
    println!("Lumen {}  {}", catalog.version, root.display());
    let mut problems = 0;
    for (name, part) in catalog.components {
        let selected = name == "core"
            || part.required
            || root.join(format!("components/{name}.installed")).is_file()
            || root
                .join(format!("extensions/{name}/plugin.json"))
                .is_file();
        if !selected {
            println!("[-] {}  未安装", part.label);
            continue;
        }
        let mut missing = 0;
        for (file, size) in &part.files {
            if !intact(root, file, *size) {
                if missing < 3 {
                    eprintln!("  缺失或大小不符  {file}");
                }
                missing += 1;
            }
        }
        problems += missing;
        println!(
            "[{}] {}  {} 个文件",
            if missing > 0 { "!" } else { "+" },
            part.label,
            part.files.len()
        );
    }
    if first == "doctor" {
        println!("检查文件存在性和大小。TikZ 另需 TeX 环境。增删组件或修复请重新运行安装程序。");
        if problems > 0 {
            return Err(format!("{problems} 个文件需要修复"));
        }
    }
    Ok(true)
}

#[test]
fn detects_missing_wrong_size_and_traversal() {
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_str().unwrap();
    let size = exe.metadata().unwrap().len();
    let dir = exe.parent().unwrap();
    assert!(intact(dir, name, size));
    assert!(!intact(dir, name, size + 1));
    assert!(!intact(dir, "../bad", size));
    assert!(!intact(dir, "missing.exe", size));
}

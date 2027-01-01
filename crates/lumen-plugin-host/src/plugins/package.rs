//! Managed packages are content-addressed and read-only by convention.
//! Ordinary listing touches descriptors and declared resources only. Full
//! hashing is reserved for installation, doctor and destructive operations.
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{self, File, Metadata},
    io::{Read, Write},
    path::{Path, PathBuf},
};

pub(super) fn segment(name: &str) -> bool {
    if name.is_empty()
        || name.starts_with('.')
        || name.ends_with(['.', ' '])
        || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        || name.contains(char::is_control)
    {
        return false;
    }
    let device = name
        .split('.')
        .next()
        .unwrap()
        .trim_end()
        .to_ascii_lowercase();
    if matches!(
        device.as_str(),
        "con" | "prn" | "nul" | "aux" | "conin$" | "conout$"
    ) {
        return false;
    }
    !["com", "lpt"].iter().any(|prefix| {
        device
            .strip_prefix(prefix)
            .is_some_and(|suffix| suffix.chars().count() == 1 && "0123456789¹²³".contains(suffix))
    })
}

fn checked(path: &Path) -> Result<Metadata, String> {
    let meta = path
        .symlink_metadata()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(windows)]
    let link = {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0 // FILE_ATTRIBUTE_REPARSE_POINT, including junctions
    };
    #[cfg(not(windows))]
    let link = meta.is_symlink();
    if link || !(meta.is_dir() || meta.is_file()) {
        return Err(format!("拒绝链接或特殊文件 {}", path.display()));
    }
    Ok(meta)
}

pub(super) fn directory(path: &Path) -> Result<(), String> {
    if checked(path)?.is_dir() {
        Ok(())
    } else {
        Err(format!("目录无效 {}", path.display()))
    }
}

pub(super) fn exists(path: &Path) -> Result<bool, String> {
    match path.symlink_metadata() {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

pub(super) fn ensure(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path).map_err(|e| e.to_string())?;
    directory(path)
}

pub(super) fn json<T: DeserializeOwned>(path: &Path, limit: u64) -> Result<(T, String), String> {
    let meta = checked(path)?;
    if !meta.is_file() || meta.len() > limit {
        return Err(format!("清单无效或过大 {}", path.display()));
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("清单过大".into());
    }
    // Parser messages can contain a verbatim, escaped-on-disk field name.
    // Do not replay control bytes from a malformed manifest in a terminal.
    let value = serde_json::from_slice(&bytes)
        .map_err(|e| format!("{}: {e}", path.display()).replace(char::is_control, " "))?;
    Ok((value, format!("{:x}", Sha256::digest(&bytes))))
}

pub(super) fn asset(dir: &Path, relative: &str) -> Result<PathBuf, String> {
    let mut path = dir.to_owned();
    for s in relative.split('/') {
        if !segment(s) {
            return Err(format!("插件资源路径无效 {relative:?}"));
        }
        path.push(s);
        checked(&path)?;
    }
    if !path.is_file() {
        return Err(format!("缺少插件文件 {relative:?}"));
    }
    Ok(path)
}

struct Tree {
    // Sorted traversal and length prefixes produce the same digest regardless
    // of filesystem enumeration order. Include directories, even empty ones.
    hash: Sha256,
    paths: Vec<PathBuf>,
    bytes: u64,
}

impl Tree {
    fn read(dir: &Path, copy: Option<&Path>) -> Result<Self, String> {
        directory(dir)?;
        let mut tree = Tree {
            hash: Sha256::new(),
            paths: vec![],
            bytes: 0,
        };
        let mut todo = vec![(dir.to_owned(), 0)];
        let mut block = vec![0; 128 * 1024];
        while let Some((folder, depth)) = todo.pop() {
            if depth > 32 {
                return Err("插件包目录过深".into());
            }
            let mut entries = Vec::new();
            let mut names = BTreeSet::new();
            for entry in fs::read_dir(&folder).map_err(|e| e.to_string())? {
                if tree.paths.len() + entries.len() >= 16384 {
                    return Err("插件包文件过多".into());
                }
                let e = entry.map_err(|e| e.to_string())?;
                let name = e
                    .file_name()
                    .into_string()
                    .map_err(|_| "需要 UTF-8 文件名")?;
                if !segment(&name) || !names.insert(name.to_lowercase()) {
                    return Err(format!("非法、隐藏或重复的插件文件名 {name:?}"));
                }
                entries.push(name);
            }
            entries.sort();
            for name in entries {
                let path = folder.join(name);
                let meta = checked(&path)?;
                let rel = path.strip_prefix(dir).unwrap();
                let dest = copy.map(|dest| dest.join(rel));
                let key = rel.to_string_lossy().replace('\\', "/");
                hash_path(&mut tree.hash, &key, meta.is_dir());
                if meta.is_dir() {
                    if let Some(d) = dest {
                        fs::create_dir(d).map_err(|e| e.to_string())?;
                    }
                    todo.push((path.clone(), depth + 1));
                } else {
                    tree.bytes = tree.bytes.saturating_add(meta.len());
                    if tree.bytes > 1024 * 1024 * 1024 {
                        return Err("插件包超过 1 GiB".into());
                    }
                    tree.hash.update(meta.len().to_le_bytes());
                    let mut output = dest
                        .as_ref()
                        .map(File::create_new)
                        .transpose()
                        .map_err(|e| e.to_string())?;
                    let mut input = File::open(&path).map_err(|e| e.to_string())?;
                    let mut left = meta.len();
                    while left > 0 {
                        let cap = left.min(block.len() as u64) as usize;
                        input
                            .read_exact(&mut block[..cap])
                            .map_err(|e| e.to_string())?;
                        if let Some(f) = &mut output {
                            f.write_all(&block[..cap]).map_err(|e| e.to_string())?;
                        }
                        tree.hash.update(&block[..cap]);
                        left -= cap as u64;
                    }
                    if input.read(&mut block[..1]).map_err(|e| e.to_string())? != 0 {
                        return Err("插件文件已改变".into());
                    }
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let executable = meta.permissions().mode() & 0o111 != 0;
                        tree.hash.update([u8::from(executable)]);
                        if let Some(f) = output {
                            f.set_permissions(fs::Permissions::from_mode(if executable {
                                0o700
                            } else {
                                0o600
                            }))
                            .map_err(|e| e.to_string())?;
                        }
                    }
                }
                tree.paths.push(path);
            }
        }
        Ok(tree)
    }
}

fn hash_path(hash: &mut Sha256, key: &str, dir: bool) {
    hash.update([u8::from(dir)]);
    hash.update((key.len() as u64).to_le_bytes());
    hash.update(key.as_bytes());
}

pub(super) fn copy(dir: &Path, stage: &Path) -> Result<String, String> {
    let tree = Tree::read(dir, Some(stage))?;
    Ok(format!("{:x}", tree.hash.finalize()))
}

pub(super) fn digest(dir: &Path) -> Result<String, String> {
    let tree = Tree::read(dir, None)?;
    Ok(format!("{:x}", tree.hash.finalize()))
}

pub(super) struct Cleanup(Vec<PathBuf>);

pub(super) fn verify(dir: &Path, digest: &str) -> Result<Cleanup, String> {
    let mut tree = Tree::read(dir, None)?;
    if format!("{:x}", tree.hash.finalize()) != digest {
        return Err(format!(
            "插件目录已被修改，请先备份并移出修改的文件 {}",
            dir.display()
        ));
    }
    tree.paths.reverse();
    tree.paths.push(dir.to_owned());
    Ok(Cleanup(tree.paths))
}

impl Cleanup {
    pub fn execute(self) -> Result<(), String> {
        // No recursive deletion: an unexpected extra file keeps its parent alive.
        for path in self.0 {
            let result = if checked(&path)?.is_dir() {
                fs::remove_dir(&path)
            } else {
                fs::remove_file(&path)
            };
            result.map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(())
    }
}

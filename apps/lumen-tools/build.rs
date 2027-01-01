//! Only an explicit release inventory grants automatic activation. Do not
//! enumerate extensions/, user directories or host registry at build time.
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
};

fn main() {
    let root = Path::new("../../extensions");
    println!("cargo:rerun-if-changed=../../extensions/distribution.json");
    let spec: BTreeMap<String, Vec<String>> =
        serde_json::from_slice(&fs::read(root.join("distribution.json")).unwrap()).unwrap();
    let mut approved = BTreeMap::new();
    let names: BTreeSet<_> = spec["aliases"].iter().collect();
    assert_eq!(names.len(), spec["aliases"].len());
    let family = env::var("CARGO_CFG_TARGET_FAMILY").unwrap();
    for rel in &spec[&family] {
        let (id, filename) = rel.split_once('/').expect("expected id/descriptor");
        assert!(
            !id.is_empty()
                && id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        );
        assert!(matches!(filename, "plugin.json" | "plugin.unix.json"));
        let path = root.join(rel);
        println!("cargo:rerun-if-changed={}", path.display());
        let bytes = fs::read(path).unwrap();
        let manifest: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(manifest["id"], id);
        if spec["aliases"].iter().any(|name| name == id) {
            assert_eq!(manifest["command"], id);
        }
        let digest = format!("{:x}", Sha256::digest(bytes));
        assert!(
            approved.insert(id, digest).is_none(),
            "duplicate bundled id"
        );
    }
    let packages = approved.into_iter().collect::<Vec<_>>();
    let policy = format!(
        r#"
pub const POLICY: lumen_plugin_host::Policy = lumen_plugin_host::Policy {{
    host_version:env!("CARGO_PKG_VERSION"),
    bundled: &{packages:?},
    reserved: &{:?},
    aliases: &{:?},
}};
"#,
        spec["reserved"], spec["aliases"]
    );
    fs::write(
        Path::new(&env::var_os("OUT_DIR").unwrap()).join("policy.rs"),
        policy,
    )
    .unwrap();
}

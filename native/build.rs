fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../runtime/conpty");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let profile = out.ancestors().nth(3).unwrap();
    for folder in [profile.join("conpty"), profile.join("deps/conpty")] {
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["conpty.dll", "OpenConsole.exe"] {
            let input = root.join(name);
            println!("cargo:rerun-if-changed={}", input.display());
            std::fs::copy(input, folder.join(name))
                .expect("Prepare the pinned ConPTY runtime first");
        }
    }
}

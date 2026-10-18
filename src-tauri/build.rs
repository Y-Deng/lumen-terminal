fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        assert_eq!(std::env::var("CARGO_CFG_TARGET_ARCH").as_deref(), Ok("x86_64"),
            "Bundled ConPTY is x64; prepare the matching Microsoft runtime before building another Windows architecture");
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../runtime/conpty");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        let profile = out.ancestors().nth(3).expect("Cargo profile directory");
        for destination in [profile.join("conpty"), profile.join("deps/conpty")] {
            std::fs::create_dir_all(&destination).unwrap();
            for name in ["conpty.dll", "OpenConsole.exe"] {
                let input = source.join(name);
                println!("cargo:rerun-if-changed={}", input.display());
                std::fs::copy(&input, destination.join(name))
                    .expect("Run node scripts/prepare-windows-runtime.mjs to download the pinned ConPTY runtime");
            }
        }
    }
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "profiles",
            "create_session",
            "write_session",
            "resize_session",
            "ack_output",
            "close_session",
            "read_graphics_resource",
            "pick_preview",
            "refresh_preview",
            "release_preview",
        ]),
    ))
    .expect("could not build Tauri application metadata");
}

//! One executable for the PTY host and optional platform command aliases.
use lumen_plugin_host::activation;
use lumen_tools::POLICY;
use std::{env, path::Path};

fn main() {
    activation::finish(start())
}
fn start() -> Result<i32, String> {
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let root = exe
        .parent()
        .and_then(Path::parent)
        .ok_or("Expected bin directory")?;
    let name = exe
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("Invalid alias")?
        .to_ascii_lowercase();
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    if name != "lumen-plugin" {
        return activation::run(POLICY, root, &name, None, &args);
    }
    if args.len() == 3 && args[0] == "--pane" {
        return activation::run(
            POLICY,
            root,
            args[2].to_str().ok_or("Missing command")?,
            Some(args[1].to_str().ok_or("Missing ID")?),
            &[],
        );
    }
    activation::dispatch(POLICY, root, &args)
}

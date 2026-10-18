// Native console shim, no shell wrapper, execution-policy or quoting dependency.
use lumen_terminal_lib::{nvim_launcher, yazi_launcher};

fn run() -> Result<i32, String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let install = nvim_launcher::installation(&executable)?;
    let mut launch = yazi_launcher::command(&install, std::env::args_os().skip(1))?;
    let status = launch
        .command
        .status()
        .map_err(|e| format!("Cannot start bundled Yazi: {e}"))?;
    // Hold the temporary config/cache until the TUI has fully exited.
    drop(launch.profile);
    Ok(status.code().unwrap_or(1))
}

fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("Lumen yazi: {error}");
            std::process::exit(1);
        }
    }
}

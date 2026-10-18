// Console executable: inherits the invoking terminal, cwd, stdin/stdout and arguments.
// Deliberately not a .cmd/.ps1 wrapper (no quoting round-trip or execution policy dependency).
use lumen_terminal_lib::nvim_launcher;

fn run() -> Result<i32, String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let install = nvim_launcher::installation(&executable)?;
    let path = nvim_launcher::shell_path(&install, std::env::var_os("PATH").as_deref())?;
    let mut cmd = nvim_launcher::editor_command(
        &install,
        std::env::var_os("LUMEN_NVIM"),
        std::env::args_os().skip(1),
    )?;
    cmd.env("PATH", path);
    cmd.status()
        .map(|status| status.code().unwrap_or(1))
        .map_err(|e| format!("Cannot start bundled Neovim: {e}"))
}

fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("Lumen nvim: {error}");
            std::process::exit(1);
        }
    }
}

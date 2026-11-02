use portable_pty::CommandBuilder;
pub fn command(shell: &str, testing: bool) -> Result<CommandBuilder, String> {
    Ok(match shell {
        "default" | "powershell" => {
            let mut c = CommandBuilder::new("powershell.exe");
            c.args(["-NoLogo", "-NoExit"]);
            if testing {
                // Test fixtures never load the user's profile or persist command history.
                c.args([
                    "-NoProfile",
                    "-Command",
                    "Import-Module PSReadLine; Set-PSReadLineOption -HistorySaveStyle SaveNothing",
                ]);
            }
            c
        }
        "cmd" => CommandBuilder::new("cmd.exe"),
        _ => return Err("Unsupported Windows shell profile".into()),
    })
}

use portable_pty::CommandBuilder;
pub fn command(shell: &str, testing: bool) -> Result<CommandBuilder, String> {
    Ok(match shell {
        "default" | "powershell" => {
            let mut c = CommandBuilder::new("powershell.exe");
            c.args(["-NoLogo", "-NoExit"]);
            if testing {
                // Test fixtures never load the user's profile or persist command history.
                c.arg("-NoProfile");
            }
            c.arg("-Command");
            // Only this shell is affected. No PowerShell profile installation.
            let prelude = if testing {
                "Import-Module PSReadLine; Set-PSReadLineOption -HistorySaveStyle SaveNothing; "
            } else {
                ""
            };
            c.arg(format!("{prelude}if ($env:LUMEN_HOME) {{ $lumenHook = Join-Path $env:LUMEN_HOME 'integrations/shell/init.ps1'; if (Test-Path -LiteralPath $lumenHook -PathType Leaf) {{ . ([ScriptBlock]::Create([IO.File]::ReadAllText($lumenHook))) }}; Remove-Variable lumenHook }}"));
            c
        }
        "cmd" => CommandBuilder::new("cmd.exe"),
        _ => return Err("Unsupported Windows shell profile".into()),
    })
}

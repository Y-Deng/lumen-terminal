# Distribution hook. Load only the shipped integration, never a user package.
if (Test-Path -LiteralPath (Join-Path $env:LUMEN_HOME 'integrations/shell/yazi.ps1') -PathType Leaf) {
    . ([ScriptBlock]::Create([IO.File]::ReadAllText((Join-Path $env:LUMEN_HOME 'integrations/shell/yazi.ps1'))))
}

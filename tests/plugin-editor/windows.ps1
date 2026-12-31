#requires -Version 7.2
# Run against the installed Windows app, in a fresh, disposable test profile.
param(
    [Parameter(Mandatory)][string]$Runtime,
    [Parameter(Mandatory)][string]$Python,
    [Parameter(Mandatory)][string]$Results
)
$ErrorActionPreference='Stop'
if (Test-Path -LiteralPath $Results) {throw 'Choose a new results directory'}
$Runtime=(Resolve-Path -LiteralPath $Runtime).Path
$Python=(Resolve-Path -LiteralPath $Python).Path
$exe=(Get-Item -LiteralPath "$Runtime/Lumen-Rune.exe").FullName
$cli=(Get-Item -LiteralPath "$Runtime/bin/lumen.exe").FullName
$source=(Get-Item -LiteralPath "$Runtime/examples/plugins/science").FullName
$d=(New-Item -ItemType Directory -Path $Results).FullName
New-Item -ItemType Directory -Path "$d/temp" | Out-Null
Set-Content -LiteralPath "$d/selection.tex" -Encoding utf8NoBOM -Value '2, 4, 6, 8'
$before=(Get-FileHash -LiteralPath "$d/selection.tex").Hash
@'
local report = {
  register=vim.fn.getreg("l"), modified=vim.bo.modified,
  first=vim.api.nvim_buf_get_lines(0,0,1,false)[1], pid=vim.fn.getpid(),
  lazy=package.loaded.lazy ~= nil, commands=vim.fn.exists(":LumenSend") == 2,
}
vim.fn.writefile({vim.json.encode(report)}, "editor-result.json")
'@ | Set-Content -LiteralPath "$d/check.lua" -Encoding utf8NoBOM
if (!('LumenPluginTestKey' -as [type])) {
    Add-Type @'
using System.Runtime.InteropServices;
public static class LumenPluginTestKey {
    [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int vk);
}
'@
}
function Invoke-LumenTestProgram([string]$Program, [string[]]$Options, [string]$Name) {
    $start=[Diagnostics.ProcessStartInfo]::new($Program)
    $start.UseShellExecute=$false
    $start.WorkingDirectory=$d
    $start.RedirectStandardError=$true
    $start.RedirectStandardOutput=$true
    $start.Environment['LUMEN_PLUGIN_STATE']="$d\plugin-state"
    $start.Environment['LUMEN_PYTHON']=$Python
    $start.Environment['LUMEN_RUNE_PLUGIN_PROBE']='1'
    $start.Environment['TEMP']="$d\temp"
    $start.Environment['TMP']="$d\temp"
    foreach ($arg in $Options) {$start.ArgumentList.Add($arg)}
    $p=[Diagnostics.Process]::Start($start)
    try {
        $stderr=$p.StandardError.ReadToEndAsync()
        $stdout=$p.StandardOutput.ReadToEndAsync()
        $clock=[Diagnostics.Stopwatch]::StartNew()
        while (!$p.WaitForExit(60)) {
            if ([LumenPluginTestKey]::GetAsyncKeyState(27) -lt 0) {throw 'Escape pressed'}
            if ($clock.Elapsed.TotalSeconds -gt 90) {throw "Timeout in $Name"}
        }
        $stderr.Result|Set-Content -LiteralPath "$d/$Name-stderr.txt"
        $stdout.Result|Set-Content -LiteralPath "$d/$Name-stdout.txt"
        if ($p.ExitCode -ne 0) {throw "Failure in $Name, exit $($p.ExitCode)"}
    } finally {
        if (!$p.HasExited) {$p.Kill($true);[void]$p.WaitForExit(5000)}
        $p.Dispose()
    }
}
Invoke-LumenTestProgram $cli @('plugin','install',$source) 'install'
Invoke-LumenTestProgram $exe @('--cwd',$d,'--test-session','--probe') 'gui'
if (Test-Path -LiteralPath "$d/failure.txt") {throw "Probe failed, see $d/failure.txt"}
$editor=Get-Content -LiteralPath "$d/editor-result.json" -Raw|ConvertFrom-Json
$ui=Get-Content -LiteralPath "$d/plugin-result.json" -Raw|ConvertFrom-Json
if (!$ui.catalog.enabled -or $ui.catalog.command -cne 'science' -or $ui.catalog.pane -cne 'float' -or
    $ui.catalog.binding -cne 'alt+shift+m') {throw 'Plugin settings mismatch'}
$expected='n=4,\quad \bar{x}=5,\quad s=2.58199'
if ($ui.selectionMode -cne 'VISUAL' -or $editor.register -cne $expected -or $ui.tex -cne $expected) {
    throw 'Unexpected selection, render or register'
}
if ($editor.modified -or !$editor.lazy -or !$editor.commands -or $editor.first -cne '2, 4, 6, 8' -or
    $before -ne (Get-FileHash -LiteralPath "$d/selection.tex").Hash) {throw 'Editor or source check failed'}
if ($ui.before -eq $ui.plugin -or $ui.before -ne $ui.after -or $ui.floatsRemaining -ne 0 -or
    !$ui.mediaReleased -or (Test-Path -LiteralPath $ui.media)) {throw 'Pane was not released'}
if (Get-ChildItem -LiteralPath "$d/temp" -Directory -Force -Filter 'lumen-preview-*') {
    throw 'Shell left a media directory after exit'
}
foreach ($file in 'plugins.png','selection.png','math.png','returned.png') {
    if ((Get-Item -LiteralPath "$d/$file").Length -lt 1024) {throw "Missing capture $file"}
}
if ((Get-Content -LiteralPath "$d/plugin-state/last/science" -Raw).Trim() -notmatch '^\d+ 0$') {
    throw 'Unexpected plugin exit'
}
Invoke-LumenTestProgram $cli @('plugin','remove','science') 'uninstall'
@{exe=(Get-FileHash -LiteralPath $exe).Hash;before=$ui.before;after=$ui.after;plugin=$ui.plugin;
    register=$editor.register;sourceUnchanged=$true;untilResultMs=$ui.untilResultMs;mediaReleased=$true;
    selectionMode=$ui.selectionMode;selectionRetried=[bool]$ui.selectionRetried
    activation='Rune on_key Alt+Shift+M, no synthetic OS modifiers';catalog=$ui.catalog;shellReleased=$true;uninstalled=$true
} | ConvertTo-Json | Tee-Object -FilePath "$d/verified.json"

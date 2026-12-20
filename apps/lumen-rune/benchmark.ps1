#requires -Version 7.2
param(
    [Parameter(Mandatory)][string]$RuneDir,
    [Parameter(Mandatory)][string]$Results,
    [string]$IcedDir,
    [switch]$KeepVisible,
    [switch]$PerfOnly,
    [ValidateRange(1,10)][int]$Rounds=3
)
$ErrorActionPreference='Stop'
if($KeepVisible -and !('RuneVisibility' -as [type])){
    Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class RuneVisibility {
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int height,uint flags);
}
"@
}
$repo=(Resolve-Path "$PSScriptRoot/../..").Path
$RuneDir=(Resolve-Path $RuneDir).Path
if ($IcedDir) { $IcedDir=(Resolve-Path $IcedDir).Path }
if (Test-Path -LiteralPath $Results) { throw 'Specify a new results directory.' }
$Results=(New-Item -ItemType Directory $Results).FullName
function Assert-Measurements([string]$Dir) {
    $run=Get-Content "$Dir/performance.json" -Raw | ConvertFrom-Json
    if (($run.grid -join 'x') -ne '158x42' -or $run.echo.n -ne 37 -or
        $run.singleCell.interval.n -ne 112 -or $run.scroll.interval.n -ne 112 -or
        !(Test-Path "$Dir/grid.png")) { throw "Incompatible performance run in $Dir" }
    Write-Host "$Dir  Echo $($run.echo.medianUs) us, scroll $($run.scroll.interval.medianUs) us, cell $($run.singleCell.interval.medianUs) us"
}
if ($IcedDir) {
    $prev=$env:LUMEN_PERF_CHECK
    try {
        $env:LUMEN_PERF_CHECK='normal'
        foreach ($i in 1..$Rounds) {
            $d="$Results/iced-$i"
            node "$repo/platforms/windows/smoke.mjs" "$IcedDir/Lumen-Iced.exe" $IcedDir $d
            if ($LASTEXITCODE) { throw "Iced run $i failed" }
            Assert-Measurements $d
        }
    } finally { $env:LUMEN_PERF_CHECK=$prev }
}
foreach ($i in 1..$Rounds) {
    $d="$Results/rune-$i"
    New-Item -ItemType Directory "$d/temp" | Out-Null
    $si=[Diagnostics.ProcessStartInfo]::new("$RuneDir/Lumen-Rune.exe")
    $si.UseShellExecute=$false
    $si.RedirectStandardError=$true
    $si.RedirectStandardOutput=$true
    $si.WorkingDirectory=$d
    if ($PerfOnly -or $i -gt 1) { $si.Environment["LUMEN_RUNE_PERF_ONLY"]="1" }
    else { [void]$si.Environment.Remove("LUMEN_RUNE_PERF_ONLY") }
    foreach ($arg in @("--test-session","--cwd",$d,"--probe")) { $si.ArgumentList.Add($arg) }
    $proc=[Diagnostics.Process]::Start($si)
    try {
        $stderr=$proc.StandardError.ReadToEndAsync()
        $stdout=$proc.StandardOutput.ReadToEndAsync()
        if ($KeepVisible) {
            # Keep only this probe above other windows without activating it.
            $timeout=[Diagnostics.Stopwatch]::StartNew()
            do {
                Start-Sleep -Milliseconds 100
                $proc.Refresh()
            } until ($proc.HasExited -or ($proc.MainWindowHandle -and $proc.MainWindowTitle -match 'Lumen' -and $timeout.ElapsedMilliseconds -gt 1000) -or $timeout.ElapsedMilliseconds -gt 8000)
            if(!$proc.HasExited -and $proc.MainWindowHandle -and $proc.MainWindowTitle -match 'Lumen'){
                [void][RuneVisibility]::SetWindowPos($proc.MainWindowHandle,[IntPtr]::new(-1),0,0,0,0,19)
            }
        }
        if (!$proc.WaitForExit(140000)) { $proc.Kill($true); $proc.WaitForExit() }
        $stderr.Result | Set-Content "$d/stderr.txt"
        $stdout.Result | Set-Content "$d/stdout.txt"
        if ($proc.ExitCode -or (Test-Path "$d/failure.txt") -or (Test-Path "$d/capture-error.txt")) {
            throw "Rune run $i failed, see $d"
        }
        Assert-Measurements $d
        if (!$PerfOnly -and $i -eq 1) {
            foreach ($file in 'smoke-ok.txt','overlay-count.txt','split.png','reader.png','neovim.png','floating.png','graphics.png','cleared.png','readable.png','settings.png','layout.png','fonts.png','nested.png') {
                if (!(Test-Path "$d/$file")) { throw "Missing $d/$file" }
            }
            Add-Type -AssemblyName System.Drawing
            $checks=@{}
            foreach ($shot in 'graphics','cleared') {
                $bitmap=[Drawing.Bitmap]::new("$d/$shot.png")
                try {
                    $red=0
                    $green=0
                    for ($y=240; $y -lt 380; $y++) {
                        for ($x=730; $x -lt 1010; $x++) {
                            $p=$bitmap.GetPixel($x,$y)
                            if ($p.R -gt 245 -and $p.G -lt 10 -and $p.B -lt 10) { $red++ }
                            if ($p.G -gt 245 -and $p.R -lt 10 -and $p.B -lt 10) { $green++ }
                        }
                    }
                    $checks[$shot]=@{red=$red;green=$green}
                } finally { $bitmap.Dispose() }
            }
            $checks | ConvertTo-Json | Set-Content "$d/pixels.json"
            if ($checks.graphics.red -lt 9500 -or $checks.graphics.green -lt 4300 -or
                $checks.cleared.red -or $checks.cleared.green) { throw "Graphics pixel mismatch, see $d/pixels.json" }
        }
    } finally { $proc.Dispose() }
}

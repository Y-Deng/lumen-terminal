#requires -Version 7.2
param(
    [Parameter(Mandatory)][string]$RuneDir,
    [Parameter(Mandatory)][string]$Results,
    [string]$IcedDir,
    [string]$RuntimeDir,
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
    if(!$PerfOnly -and $i -eq 1){
        Add-Type -AssemblyName System.Drawing
        $b=[Drawing.Bitmap]::new(640,246)
        $g=[Drawing.Graphics]::FromImage($b)
        try{
            $g.Clear([Drawing.Color]::FromArgb(22,38,54))
            for($j=0;$j -lt 28;$j++){
                $ht=[int](16+184*[Math]::Exp(-[Math]::Pow(($j-13)/7,2)))
                $g.FillRectangle([Drawing.Brushes]::MediumTurquoise,14+$j*22,226-$ht,16,$ht)
            }
            $b.Save("$d/diagram.png",[Drawing.Imaging.ImageFormat]::Png)
        }finally{$g.Dispose();$b.Dispose()}
        @'
文档来自当前缓冲区，保留尚未写入磁盘的修改。

## Measurements

The normalized distribution has an integral of $1$ over the domain.

$\int_0^1 2x\,dx = 1$

![Distribution](diagram.png)

| Quantity | Value |
| --- | ---: |
| Samples | 28 |
| Integral | 1 |
'@|Set-Content "$d/reader-note.md" -Encoding utf8NoBOM
        @'
\section{Measurement}
The fit uses $M_h^2$ and $z$.

\begin{equation}
\int_0^1 x^2\,dx = \frac{1}{3}
\end{equation}
'@|Set-Content "$d/notes.tex" -Encoding utf8NoBOM
    }
    $si=[Diagnostics.ProcessStartInfo]::new("$RuneDir/Lumen-Rune.exe")
    $si.UseShellExecute=$false
    $si.RedirectStandardError=$true
    $si.RedirectStandardOutput=$true
    $si.WorkingDirectory=$d
    if ($PerfOnly -or $i -gt 1) { $si.Environment["LUMEN_RUNE_PERF_ONLY"]="1" }
    else { [void]$si.Environment.Remove("LUMEN_RUNE_PERF_ONLY") }
    foreach ($arg in @("--test-session","--cwd",$d,"--probe")) { $si.ArgumentList.Add($arg) }
    if ($RuntimeDir) {
        $si.ArgumentList.Add("--runtime-dir")
        $si.ArgumentList.Add((Resolve-Path -LiteralPath $RuntimeDir).Path)
    }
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
            foreach($f in 'ime-shell.png','ime-preedit.png','ime-nvim.png','ime-window.json','ime-route.json'){
                if(!(Test-Path -LiteralPath "$d/$f")){throw "Missing $f"}
            }
            $expected="中文输入，测试！"
            $bytes=[Text.Encoding]::UTF8.GetBytes($expected) -join ','
            $inputTraces=Get-Content "$d/pty-input-*.jsonl"
            $commits=@($inputTraces | Where-Object {$_.Contains($bytes)})
            $late=[Text.Encoding]::UTF8.GetBytes("迟") -join ','
            if ($commits.Count -ne 2 -or ($inputTraces -match '122,104,111,110,103') -or ($inputTraces -match $late) -or
                [IO.File]::ReadAllText("$d/ime-ps.txt") -cne $expected -or
                [IO.File]::ReadAllText("$d/ime-nvim.txt").TrimEnd([char[]](13,10)) -cne $expected) {
                throw 'IME text missing, leaked or duplicated in terminal'
            }
            $context=Get-Content "$d/ime-window.json" -Raw|ConvertFrom-Json
            $route=@(Get-Content "$d/ime-route.json" -Raw|ConvertFrom-Json)
            if($context.focused -and (!$context.posted -or ($route -join ',') -notmatch 'enabled,disabled')) {
                throw 'The focused window did not deliver the Windows IME lifecycle to Rune'
            }
            @{commitWrites=$commits.Count;preeditLeaked=$false;powerShell=$true;neovim=$true;windowsEvents=$route;
              windowsContext=$context;physicalCandidateSelectionTested=$false}|ConvertTo-Json -Depth 4|Set-Content "$d/ime-result.json"
            foreach ($file in 'smoke-ok.txt','overlay-count.txt','split.png','reader.png','reader-note.png','reader-image.png','reader-tex.png','neovim.png','floating.png','graphics.png','cleared.png','readable.png','settings.png','layout.png','fonts.png','nested.png','explorer.png','explorer-glyphs.txt') {
                if (!(Test-Path "$d/$file")) { throw "Missing $d/$file" }
            }
            Add-Type -AssemblyName System.Drawing
            # Verify the three separate headers and the uncovered grid after Alt+F.
            $stack=[Drawing.Bitmap]::new("$d/floating.png")
            $clear=[Drawing.Bitmap]::new("$d/uncovered.png")
            $base=[Drawing.Bitmap]::new("$d/split.png")
            try {
                $rails=@(foreach($y in 128,160,192){$stack.GetPixel(421,$y).ToArgb()})
                $clean=0
                for($x=20;$x -lt 610;$x+=3){
                    for($y=60;$y -lt 780;$y+=4){
                        if($clear.GetPixel($x,$y).ToArgb() -eq $base.GetPixel($x,$y).ToArgb()){$clean++}
                    }
                }
                @{railColors=$rails;restoredPixels=$clean}|ConvertTo-Json|Set-Content "$d/layer-check.json"
                if(($rails|Sort-Object -Unique).Count -ne 3 -or $clean -lt 34000){throw 'Float stack or Alt+F cleanup mismatch'}
            } finally { $stack.Dispose();$clear.Dispose();$base.Dispose() }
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
            # At the fixed 1440x920 acceptance size the icon column starts at
            # x=755. Compare silhouettes, so recolouring one missing-glyph box
            # for every extension cannot satisfy this check.
            $bitmap=[Drawing.Bitmap]::new("$d/explorer.png")
            try {
                $shapes=@{}
                $names='appendices','data','figures','README.md','figure.png','main.pdf','main.tex'
                for ($row=0; $row -lt $names.Count; $row++) {
                    $mask=[Text.StringBuilder]::new()
                    for($y=127+20*$row;$y -lt 147+20*$row;$y++){
                        for($x=755;$x -lt 771;$x++){
                            $p=$bitmap.GetPixel($x,$y)
                            [void]$mask.Append([int]($p.R -gt 125 -or $p.G -gt 125 -or $p.B -gt 125))
                        }
                    }
                    $shapes[$names[$row]]=$mask.ToString()
                }
                if(($shapes.Values|Sort-Object -Unique).Count -lt 5 -or
                    ($shapes.Values | Where-Object { $_ -notmatch '111' }) -or
                    $shapes['data'] -ne $shapes['figures']){
                    throw "Missing or repeated file icons in $d/explorer.png"
                }
                $shapes |ConvertTo-Json|Set-Content "$d/icon-masks.json"
            } finally { $bitmap.Dispose() }
        }
    } finally { $proc.Dispose() }
}

#requires -Version 7.2
# Test only our own isolated Windows sessions. No global key injection.
param(
    [Parameter(Mandatory)][string]$RuneDir,
    [Parameter(Mandatory)][string]$Results,
    [string]$RuntimeDir,
    [ValidateSet('window','exit','manual','startup','controls')][string[]]$Scenarios=@('window','exit','manual','startup','controls')
)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath "$RuneDir/Lumen-Rune.exe").Path
if (Test-Path -LiteralPath $Results) { throw 'Use a new results directory' }
$root = (New-Item -ItemType Directory -Path $Results).FullName
Add-Type -AssemblyName System.Drawing
Add-Type -Namespace Lumen -Name GuardInput -MemberDefinition '
    [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int key);
'
function Test-LumenPlanes([string]$Directory) {
    $bmp = [Drawing.Bitmap]::new("$Directory/layers.png")
    try {
        $factor = $bmp.Width / [double](Get-Content "$Directory/width.txt")
        $white = @()
        foreach ($n in 0..3) {
            $left = 6 + (2 + 7*$n)*9
            $top = 40 + 6 + 2*20
            $count=0
            foreach ($x in 1..34) {
                foreach ($y in 1..18) {
                    $pixel = $bmp.GetPixel([int](($left+$x)*$factor), [int](($top+$y)*$factor))
                    if ($pixel.G -gt 125 -and $pixel.R -gt 125 -and $pixel.B -gt 125) { $count++ }
                }
            }
            $white += $count
            $fill = $bmp.GetPixel([int](($left+4)*$factor), [int](($top+10)*$factor))
            $unfilled = $bmp.GetPixel([int](($left+6)*$factor), [int](($top+27)*$factor))
            if ($unfilled.R -lt 210 -or $unfilled.B -gt 45) { throw "Image $n missing on default cells" }
            if ($n -eq 0) {
                if ($fill.B -lt 210 -or $fill.R -gt 45) { throw "Deep plane covered a blue cell" }
            } elseif ($fill.R -lt 210 -or $fill.B -gt 45) { throw "Hidden image $n" }
            if (($n -lt 3 -and $count -lt 8) -or ($n -eq 3 -and $count -gt 0)) { throw "Incorrect glyph layer $n (white pixels $count)" }
        }
        return $white
    } finally { $bmp.Dispose() }
}
$report=[ordered]@{sha256=(Get-FileHash -LiteralPath $exe).Hash}
foreach ($case in $Scenarios) {
    $dir = (New-Item -ItemType Directory -Path "$root/$case").FullName
    if ($case -in 'startup','manual') {
        $settings=(New-Item -ItemType Directory -Path "$dir/RuneSettings").FullName
        $workspaces = @(1..32 | ForEach-Object {
            @{name="test $_";tree=@{Leaf=$_};focus=$_;floats=@();show_floats=$false}
        })
        @{version=1;active=19;workspaces=$workspaces} | ConvertTo-Json -Depth 8 | Set-Content "$settings/layout.json" -Encoding utf8NoBOM
        @{restore_layout=($case -eq 'startup')} | ConvertTo-Json | Set-Content "$settings/display.json" -Encoding utf8NoBOM
    }
    $si=[Diagnostics.ProcessStartInfo]::new($exe)
    $si.UseShellExecute=$false
    $si.WindowStyle='Hidden'
    $si.WorkingDirectory=$dir
    $si.RedirectStandardError=$true
    $si.Environment['LUMEN_RUNE_GUARDS']=$case
    foreach ($arg in '--test-session','--probe','--cwd',$dir) { $si.ArgumentList.Add($arg) }
    if ($RuntimeDir) {
        $si.ArgumentList.Add('--runtime-dir')
        $si.ArgumentList.Add((Resolve-Path -LiteralPath $RuntimeDir).Path)
    }
    $p=[Diagnostics.Process]::Start($si)
    $stderr=$p.StandardError.ReadToEndAsync()
    try {
        $stop=[DateTime]::UtcNow.AddSeconds(60)
        $request=1
        while (!$p.WaitForExit(60)) {
            if ([Lumen.GuardInput]::GetAsyncKeyState(27) -lt 0) { throw 'Cancelled by Escape' }
            if ([DateTime]::UtcNow -ge $stop) { throw "Timed out in $case" }
            if (Test-Path -LiteralPath "$dir/request$request") {
                $p.Refresh()
                if (!$p.CloseMainWindow()) { throw 'WM_CLOSE failed' }
                $request++
            }
        }
        $stderr.Result | Set-Content "$dir/stderr.log"
        if ($p.ExitCode -ne 0 -or (Test-Path "$dir/failure.txt")) { throw "Failed $case ($($p.ExitCode))" }
        if ($case -eq 'window') {
            foreach ($file in 'layers.png','copy.png','quit.png','protected.txt') {
                if (!(Test-Path -LiteralPath "$dir/$file")) { throw "Missing $file" }
            }
            $report.whitePixels = @(Test-LumenPlanes $dir)
            $report.closeRequests=$request-1
            $report.window=Get-Content -LiteralPath "$dir/protected.txt"
        } elseif ($case -eq 'controls') {
            foreach ($file in 'controlled.json','move.png','resized.png','locked.png','tab.png','mode.png') {
                if (!(Test-Path -LiteralPath "$dir/$file")) { throw "Missing $file" }
            }
            $report.controls=Get-Content -Raw -LiteralPath "$dir/controlled.json" | ConvertFrom-Json
            if (!$report.controls.restored -or !$report.controls.stablePid -or $report.controls.keys.Count -lt 6) {
                throw 'Incomplete controls probe'
            }
        } elseif ($case -eq 'exit') {
            if ((Get-Content -LiteralPath "$dir/last.txt") -ne 'LAST' -or $request -ne 1) { throw 'Shell exit interrupted' }
            $report.lastShellExited = $true
        } else {
            if ((Get-Content -LiteralPath "$dir/restored.txt") -ne '32 19') { throw 'Missing full restore' }
            $saved=Get-Content "$settings/layout.json" -Raw | ConvertFrom-Json
            if ($saved.workspaces.Count -ne 32 -or $saved.active -ne 19) { throw 'Saved layout differs' }
            $report[$case]=@{tabs=$saved.workspaces.Count;activeIndex=$saved.active}
        }
    } finally {
        if (!$p.HasExited) { $p.Kill($true) }
        $p.Dispose()
    }
}
$report | ConvertTo-Json | Tee-Object -FilePath "$root/verified.json"

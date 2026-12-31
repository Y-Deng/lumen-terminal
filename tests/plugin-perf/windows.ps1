#requires -Version 7.2
# Run via pwsh -NoProfile -File. Use a fresh, short Results directory.
# Delegates to Lumen's window-scoped probes, never SendKeys or SendInput.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Runtime,
    [Parameter(Mandatory)][string]$Results,
    [switch]$WindowCapture,
    [ValidateSet('idle','ime','write','echo','dense','burst','rich','float','worker')]
    [string[]]$Cases=@('idle','ime','write','echo','dense','burst','rich','float','worker')
)
$ErrorActionPreference='Stop'
if(!$IsWindows){throw 'Windows only'}
$app=(Resolve-Path "$PSScriptRoot/../../apps/lumen-rune").Path
$runtime=(Resolve-Path -LiteralPath $Runtime).Path
$exe=Join-Path $runtime 'Lumen-Rune.exe'
if(!(Test-Path -LiteralPath $exe) -or (Test-Path -LiteralPath $Results)){throw 'Use an installed runtime and fresh Results folder'}
$outDir=(New-Item -ItemType Directory $Results).FullName
if(!('LumenPerfKeys' -as [type])){
    Add-Type @"
using System.Runtime.InteropServices;
public static class LumenPerfKeys {
   [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int vk);
}
"@
}
function Test-LumenAbort {
    if([LumenPerfKeys]::GetAsyncKeyState(27) -ne 0){throw 'Escape: stop the benchmark'}
}
function Measure-LumenIdle {
    $dir=(New-Item -ItemType Directory "$outDir/idle").FullName
    New-Item -ItemType Directory "$dir/temp"|Out-Null
    $si=[Diagnostics.ProcessStartInfo]::new($exe)
    $si.UseShellExecute=$false
    $si.RedirectStandardError=$true
    $si.WorkingDirectory=$dir
    foreach($arg in '--test-session','--cwd',$dir,'--runtime-dir',$runtime){$si.ArgumentList.Add($arg)}
    $proc=[Diagnostics.Process]::Start($si)
    try {
        $stderr=$proc.StandardError.ReadToEndAsync()
        $timer=[Diagnostics.Stopwatch]::StartNew()
        do {
            Test-LumenAbort
            Start-Sleep -Milliseconds 60
            $proc.Refresh()
            if($proc.HasExited -or $timer.ElapsedMilliseconds -gt 15000){throw 'No live window'}
            $trace=Get-ChildItem -LiteralPath $dir -Filter 'pty-input-*.jsonl'|Select-Object -First 1
            # Windows directory enumeration can report zero until the writer closes.
            if ($trace) { $trace.Refresh() }
        } until($trace -and $trace.Length -gt 0)
        $first=$timer.ElapsedMilliseconds
        # Workers can continue warming up for seconds after the first prompt.
        # Keep the early CPU work separate from the settled 10 s sample.
        for($step=0;$step -lt 80;$step++){
            Start-Sleep -Milliseconds 100
            Test-LumenAbort
        }
        $proc.Refresh()
        $cpu=$proc.TotalProcessorTime
        $warmup=$timer.ElapsedMilliseconds
        $timer.Restart()
        for($step=0;$step -lt 100;$step++){
            Start-Sleep -Milliseconds 100
            Test-LumenAbort
        }
        $proc.Refresh()
        if($proc.HasExited){throw 'Window exited'}
        $idle=[ordered]@{
            firstPtyInputMs=$first
            warmupMs=$warmup
            warmupCpuMs=$cpu.TotalMilliseconds
            durationMs=$timer.ElapsedMilliseconds
            cpuMs=($proc.TotalProcessorTime-$cpu).TotalMilliseconds
            workingSet=$proc.WorkingSet64
            peakWorkingSet=$proc.PeakWorkingSet64
            privateBytes=$proc.PrivateMemorySize64
        }
        $idle|ConvertTo-Json|Set-Content "$dir/idle.json"
    } finally {
        if(!$proc.HasExited){$proc.Kill($true);[void]$proc.WaitForExit(5000)}
        $stderr.Result|Set-Content "$dir/stderr.txt"
        $proc.Dispose()
    }
}
$previous=@{}
try {
    foreach($name in 'TEMP','TMP','LUMEN_PLUGIN_STATE','LUMEN_NVIM_STATE','LUMEN_YAZI_STATE','LUMEN_RASTER_ONLY'){
        $previous[$name]=[Environment]::GetEnvironmentVariable($name)
        $value=if($name -ne 'LUMEN_RASTER_ONLY'){(New-Item -Path "$outDir/$name" -ItemType Directory).FullName}
        [Environment]::SetEnvironmentVariable($name,$value)
    }
    [ordered]@{
        sha256=(Get-FileHash $exe).Hash
        version=(Get-Item $exe).VersionInfo.ProductVersion
        date=Get-Date -Format o
        os=[Environment]::OSVersion.VersionString
        cases=$Cases
        capture=$WindowCapture.IsPresent
    } | ConvertTo-Json | Set-Content "$outDir/run.json"
    foreach($test in $Cases){
        Test-LumenAbort
        $loc=Join-Path $outDir $test
        Write-Output "Testing $test"
        switch ($test) {
            idle   { Measure-LumenIdle }
            ime    { & "$app/measure-ime.ps1" -RuneDir $runtime -Results $loc }
            write  { & "$app/measure-input.ps1" -Exe $exe -Results $loc -Samples 32 }
            echo   { & "$app/measure-input.ps1" -Exe $exe -Results $loc -Samples 32 -Echo }
            dense  { & "$app/measure-flow.ps1" -Exe $exe -Results $loc -Count 42 -Passes 3 -Dense -WindowCapture:$WindowCapture }
            burst  { & "$app/measure-flow.ps1" -Exe $exe -Results $loc -Count 96 -Burst -WindowCapture:$WindowCapture }
            rich   { & "$app/measure-flow.ps1" -Exe $exe -Results $loc -Rich -WindowCapture:$WindowCapture }
            float  { & "$app/measure-flow.ps1" -Exe $exe -Results $loc -Floating -WindowCapture:$WindowCapture }
            worker { & "$app/measure-residency.ps1" -Runtime $runtime -Results $loc }
        }
    }
} finally {
    foreach($name in $previous.Keys){[Environment]::SetEnvironmentVariable($name,$previous[$name])}
}

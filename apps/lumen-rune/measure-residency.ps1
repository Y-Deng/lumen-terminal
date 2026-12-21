#requires -Version 7.2
# Run a real packaged helper for a long sequence of distinct LaTeX layouts.
# No editor or external model. Sample private bytes after complete replies.
param([Parameter(Mandatory)][string]$Runtime,[Parameter(Mandatory)][string]$Results)
$ErrorActionPreference='Stop'
if(Test-Path -LiteralPath $Results){throw 'Use a fresh directory'}
$root=(New-Item -ItemType Directory -Path $Results).FullName
$Runtime=(Resolve-Path -LiteralPath $Runtime).Path
$start=[Diagnostics.ProcessStartInfo]::new("$Runtime/bin/lumen-preview.exe")
$start.ArgumentList.Add('--math')
$start.WorkingDirectory=$root
$start.UseShellExecute=$false
$start.CreateNoWindow=$true
$start.RedirectStandardInput=$true
$start.RedirectStandardOutput=$true
$start.StandardInputEncoding=[Text.UTF8Encoding]::new($false)
$start.Environment['LUMEN_HOME']=$Runtime
$start.Environment['LUMEN_MEDIA_DIR']=$root
$start.Environment['LUMEN_MATH_OWNER']='00f00f00f00f00aa'
[void]$start.Environment.Remove("LUMEN_RASTER_ONLY")
$p=[Diagnostics.Process]::Start($start)
try {
    $samples=foreach($batch in 0..74){
        $requests=foreach($i in 1..16){
            $n=16*$batch+$i
            $source='\int_0^1 z^{'+$n+'}D(z)\,\mathrm{d}z = \sum_{j=1}^N\frac{a_j}{j+'+$n+'}\tag{'+$n+'}'
            @{format='math';compact=$false;source=$source;foreground='#ced9ea';font='Microsoft YaHei UI'}
        }
        $inputLine=ConvertTo-Json -Depth 4 -Compress -InputObject $requests
        $clock=[Diagnostics.Stopwatch]::StartNew()
        $p.StandardInput.WriteLine($inputLine)
        $read=$p.StandardOutput.ReadLineAsync()
        if(!$read.Wait(22000)){throw "Timed out at $batch"}
        $clock.Stop()
        $response=$read.Result | ConvertFrom-Json
        if($response.results.Count -ne 16 -or @($response.results|Where-Object {!$_.id -or !$_.vector -or !$_.paths}).Count){throw "Invalid result at batch $batch"}
        $p.Refresh()
        [ordered]@{layouts=$n;privateBytes=$p.PrivateMemorySize64;workingBytes=$p.WorkingSet64;ms=$clock.Elapsed.TotalMilliseconds}
    }
    $p.StandardInput.Close()
    if(!$p.WaitForExit(10000) -or $p.ExitCode){throw "Worker exit error"}
    $report=[ordered]@{helperSha256=(Get-FileHash $start.FileName).Hash;samples=$samples}
    $report|ConvertTo-Json -Depth 5|Set-Content -Encoding utf8NoBOM "$root/residency.json"
    $samples|Where-Object {$_.layouts -in 16,400,800,1200}|ForEach-Object {"$($_.layouts) layouts $([math]::Round($_.privateBytes/1MB,1)) MiB private"}
}finally{
    if(!$p.HasExited){$p.Kill($true);$p.WaitForExit()}
    $p.Dispose()
}

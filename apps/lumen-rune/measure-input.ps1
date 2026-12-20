#requires -Version 7.2
# Windows key message -> PTY writer trace or PowerShell redraw on the reader.
# -Echo expects a short prompt and PowerShell redrawing the full input line.
param(
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][string]$Results,
    [string]$Runtime,
    [switch]$Echo,
    [ValidateRange(4,80)][int]$Samples=40
)
$ErrorActionPreference='Stop'
$Exe=(Resolve-Path -LiteralPath $Exe).Path
if (!$Runtime) { $Runtime=Split-Path -Parent $Exe }
$Runtime=(Resolve-Path -LiteralPath $Runtime).Path
if(Test-Path -LiteralPath $Results){throw 'Use a fresh directory.'}
$d=(New-Item -ItemType Directory $Results).FullName
New-Item -ItemType Directory "$d/temp" | Out-Null
if (!('LumenInputProbeV2' -as [type])) {
Add-Type @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Threading;
using System.Runtime.InteropServices;
public static class LumenInputProbeV2 {
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int height,uint flags);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int v);
    public static long[] Run(IntPtr h,int pid,string trace,int n,bool echo) {
        var times=new List<long>();
        using(var f=new FileStream(trace,FileMode.Open,FileAccess.Read,FileShare.ReadWrite|FileShare.Delete,1)){
            f.Seek(0,SeekOrigin.End);
            var bytes=new byte[4096];
            for(int i=0;i<n;i++){
                Thread.Sleep(18+i%5);
                uint current;
                GetWindowThreadProcessId(h,out current);
                if (current!=pid || GetAsyncKeyState(27)<0) throw new Exception("Window changed or Escape");
                long start=Stopwatch.GetTimestamp();
                // Post a single x press + release only to this isolated test window.
                if(!PostMessage(h,0x100,(IntPtr)88,(IntPtr)0x2d0001)||
                   !PostMessage(h,0x101,(IntPtr)88,(IntPtr)unchecked((int)0xc02d0001))) throw new Exception("Post failed");
                int consecutive=0;
                bool found=false;
                while(!found) {
                    if (Stopwatch.GetTimestamp()-start>Stopwatch.Frequency*2)
                        throw new Exception("Missing PTY event at key "+(i+1));
                    if(!echo) {
                        if(f.ReadByte()==10) break;
                        Thread.SpinWait(80);
                        continue;
                    }
                    int len=f.Read(bytes,0,bytes.Length);
                    if(len==0) Thread.SpinWait(80);
                    for(int j=0;j<len;j++){
                        consecutive=bytes[j]==120 ? consecutive+1 : 0;
                        if(consecutive==i+1) { found=true; break; }
                    }
                }
                times.Add((Stopwatch.GetTimestamp()-start)*1000000/Stopwatch.Frequency);
            }
        }
        return times.ToArray();
    }
}
"@
}
$si=[Diagnostics.ProcessStartInfo]::new($Exe)
$si.WorkingDirectory=$d
$si.UseShellExecute=$false
$si.RedirectStandardError=$true
foreach ($arg in @('--test-session','--cwd',$d,'--runtime-dir',$Runtime)) {$si.ArgumentList.Add($arg)}
$proc=[Diagnostics.Process]::Start($si)
try {
    $stderr=$proc.StandardError.ReadToEndAsync()
    $clock=[Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 150
        $proc.Refresh()
        if ($proc.HasExited -or $clock.ElapsedMilliseconds -gt 15000) {throw 'No test window'}
        $file=Get-ChildItem "$d/pty-input-*.jsonl" | Select-Object -First 1
    } until ($proc.MainWindowHandle -and $proc.MainWindowTitle -match 'Lumen' -and $file -and $file.Length -gt 0)
    [void][LumenInputProbeV2]::SetWindowPos($proc.MainWindowHandle,[IntPtr]::new(-1),0,0,0,0,19)
    Start-Sleep -Milliseconds 1200
    $before=@(Get-Content $file.FullName).Count
    $trace=if($Echo){(Get-Item "$d/$($file.BaseName.Replace('pty-input-', 'pty-')).bin").FullName}else{$file.FullName}
    $us=[LumenInputProbeV2]::Run($proc.MainWindowHandle,$proc.Id,$trace,$Samples,$Echo.IsPresent)
    Start-Sleep -Milliseconds 100
    $sent=@(Get-Content $file.FullName |Select-Object -Skip $before)
    if($sent.Count -ne $Samples -or ($sent |Where-Object {$_ -ne '{"bytes":[120]}'})){throw "Unexpected PTY input sequence"}
    $sorted=@($us|Select-Object -Skip 3|Sort-Object)
    $data=[ordered]@{n=$sorted.Count;medianUs=$sorted[[math]::Floor($sorted.Count/2)];p95Us=$sorted[[math]::Floor($sorted.Count*0.95)];samplesUs=$us;exeSha256=(Get-FileHash $Exe).Hash}
    $data.endpoint=if($Echo){'pty-reader'}else{'pty-writer'}
    $data|ConvertTo-Json|Set-Content "$d/input.json"
    "$d median $($data.medianUs) us  p95 $($data.p95Us) us"
} finally {
    if (!$proc.HasExited) {$proc.Kill($true); $proc.WaitForExit()}
    $stderr.Result|Set-Content "$d/stderr.txt"
    $proc.Dispose()
}

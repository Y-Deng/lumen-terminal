#requires -Version 7.2
# Use only an isolated --test-session. Observe the right pane in screen pixels.
param([Parameter(Mandatory)][string]$Runtime,[Parameter(Mandatory)][string]$Results,
      [switch]$CheckDirectory,[switch]$SystemOnly,[switch]$Secondary,[switch]$HelperOnly)
$ErrorActionPreference='Stop'
$Runtime=(Resolve-Path -LiteralPath $Runtime).Path
if(!$IsWindows -or (Test-Path -LiteralPath $Results)){throw 'Use a fresh Results path on Windows'}
$dir=(New-Item -Path $Results -ItemType Directory).FullName
$docs=(New-Item -Path "$dir/docs" -ItemType Directory).FullName
New-Item -ItemType Directory "$dir/temp","$dir/xdg"|Out-Null
Add-Type -AssemblyName System.Drawing
$bmp=[Drawing.Bitmap]::new(580,320)
$gfx=[Drawing.Graphics]::FromImage($bmp)
try{
    $gfx.Clear([Drawing.Color]::FromArgb(243,12,188))
    $bmp.Save("$docs/01.png",[Drawing.Imaging.ImageFormat]::Png)
}finally{$gfx.Dispose();$bmp.Dispose()}
'Plain text after a picture'|Set-Content "$docs/02.txt"
'Plain text after a PDF'|Set-Content "$docs/04.txt"
# A deterministic one-page PDF with a green rectangle, no external tools.
$stream="0.05 0.92 0.18 rg 0 0 580 320 re f`n"
$objects=@(
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 580 320] /Contents 4 0 R /Resources << >> >>',
    "<< /Length $($stream.Length) >>`nstream`n${stream}endstream"
)
$pdf="%PDF-1.4`n"
$entries="xref`n0 5`n0000000000 65535 f `n"
foreach($n in 1..4){
    $entries+=$pdf.Length.ToString('D10')+" 00000 n `n"
    $pdf+="$n 0 obj`n$($objects[$n-1])`nendobj`n"
}
$pdf+=$entries+"trailer`n<< /Size 5 /Root 1 0 R >>`nstartxref`n$($pdf.Length)`n%%EOF`n"
[IO.File]::WriteAllText("$docs/03.pdf",$pdf,[Text.Encoding]::ASCII)
# New Windows packages provide a Yazi-only single-page helper. Check its
# boundaries directly too, always using throwaway source and cache folders.
$helper="$Runtime/extensions/yazi/bin/pdftoppm.exe"
function Invoke-LumenYaziPage([string]$source,[string]$prefix,[string]$page='1'){
    $si=[Diagnostics.ProcessStartInfo]::new($helper)
    $si.UseShellExecute=$false
    $si.CreateNoWindow=$true
    $si.RedirectStandardError=$true
    $si.Environment['YAZI_CACHE_HOME']=$cache
    foreach($arg in '-f',$page,'-l',$page,'-singlefile','-jpeg','-jpegopt','quality=85',$source,$prefix){
        $si.ArgumentList.Add($arg)
    }
    $child=[Diagnostics.Process]::Start($si)
    try {
        if(!$child.WaitForExit(25000)){ $child.Kill($true);throw 'PDF helper hung' }
        $child.ExitCode
    } finally { $child.Dispose() }
}
$privatePdf=Test-Path -LiteralPath $helper -PathType Leaf
if($privatePdf){
    $cache=(New-Item -ItemType Directory "$dir/pdf-cases").FullName
    if((Invoke-LumenYaziPage "$docs/03.pdf" "$cache/A") -ne 0){throw 'PDF helper failed'}
    $hash=(Get-FileHash -LiteralPath "$cache/A.jpg").Hash
    if((Invoke-LumenYaziPage "$docs/03.pdf" "$cache/A") -eq 0 -or
       (Get-FileHash -LiteralPath "$cache/A.jpg").Hash -ne $hash){throw 'PDF helper replaced a file'}
    if((Invoke-LumenYaziPage "$docs/03.pdf" "$dir/outside") -eq 0 -or
       (Test-Path -LiteralPath "$dir/outside.jpg")){throw 'PDF helper accepted an unrelated directory'}
    if((Invoke-LumenYaziPage "$docs/03.pdf" "$cache/B" '2') -eq 0 -or
       (Invoke-LumenYaziPage "$docs/01.png" "$cache/C") -eq 0 -or
       (Get-ChildItem -LiteralPath $cache -Force).Count -ne 1){throw 'PDF helper accepted bad input or left residue'}
}
if($HelperOnly){
    if(!$privatePdf){throw 'No private PDF helper in this runtime'}
    'PASS  Yazi PDF cache boundaries, page range, malformed data, no overwrites'
    return
}
if(!('LumenFileProbe' -as [type])){
Add-Type @'
using System;
using System.Runtime.InteropServices;

public static class LumenFileProbe {
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint key,uint map);
    [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h,ref Point p);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h,out Rect r);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleBitmap(IntPtr dc, int width, int height);
    [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc, IntPtr obj);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr obj);
    [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int height,uint flags);
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
    [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc,int x,int y);
    [StructLayout(LayoutKind.Sequential)] struct Point { public int x,y; }
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int left,top,right,bottom; }
    public static void Guard(IntPtr h,int pid){
        GetWindowThreadProcessId(h,out uint owner);
        if(owner!=pid || GetAsyncKeyState(27)!=0)throw new Exception("Window changed or Escape");
    }
    public static void Place(IntPtr h,int pid,int x,int y) {
        Guard(h,pid);
        if(!SetWindowPos(h,new IntPtr(-1),x,y,1120,780,16u))throw new Exception("Cannot position test window");
    }
    public static void Key(IntPtr h,int pid, uint key) {
        Guard(h,pid);
        int scan=(int)(1 | MapVirtualKey(key,0)<<16);
        if(!PostMessageW(h,0x100,(IntPtr)key,(IntPtr)scan) ||
           !PostMessageW(h,0x101,(IntPtr)key,(IntPtr)(scan | unchecked((int)0xc0000000))))
            throw new Exception("Key rejected");
    }
    public static void UpperQ(IntPtr h,int pid){
        Guard(h,pid);
        if(!PostMessageW(h,0x102,(IntPtr)'Q',(IntPtr)1))throw new Exception("Q rejected");
    }
    public static int[] Count(IntPtr h,int pid) {
        Guard(h,pid);
        if(!GetClientRect(h,out Rect rect)||rect.right<500||rect.bottom<340)throw new Exception("Bad window size");
        int magenta=0,green=0;
        var dc=GetDC(IntPtr.Zero);
        var p0=new Point{x=rect.right*66/100,y=rect.bottom*33/100};
        var scratch=IntPtr.Zero;
        var original=IntPtr.Zero;
        var bitmap=IntPtr.Zero;
        try{
            if(!ClientToScreen(h,ref p0))throw new Exception("Missing origin");
            if(WindowFromPoint(p0)!=h){
                scratch=CreateCompatibleDC(dc);
                bitmap=CreateCompatibleBitmap(dc,rect.right,rect.bottom);
                original=SelectObject(scratch,bitmap);
                if(!PrintWindow(h,scratch,3u))throw new Exception("Test window covered, PrintWindow failed");
            }
            int lit=0;
            for(int x=66;x<=84;x+=3)for(int y=33;y<=57;y+=4){
                var p=new Point{x=rect.right*x/100,y=rect.bottom*y/100};
                if(scratch==IntPtr.Zero && (!ClientToScreen(h,ref p)||WindowFromPoint(p)!=h))throw new Exception("Test area covered");
                uint color=GetPixel(scratch==IntPtr.Zero?dc:scratch,p.x,p.y);
                if(color!=0 && color!=0xffffffff)lit++;
                uint r=color&255,g=(color>>8)&255,b=(color>>16)&255;
                if(r>200&&g<60&&b>145)magenta++;
                if(r<65&&g>190&&b<100)green++;
            }
            if(lit<10)throw new Exception("Unavailable test pixels");
        } finally {
            if(scratch!=IntPtr.Zero){ SelectObject(scratch,original);DeleteObject(bitmap);DeleteDC(scratch); }
            ReleaseDC(IntPtr.Zero,dc);
        }
        return new int[]{magenta,green};
    }
}
'@
}
$events=[Collections.Generic.List[object]]::new()
function Wait-LumenPreview([string]$marker){
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $stable=0
    do {
        Start-Sleep -Milliseconds 90
        $counts=[LumenFileProbe]::Count($h,$proc.Id)
        $correct=switch($marker){
            png { $counts[0] -ge 12 -and !$counts[1] }
            pdf { $counts[1] -ge 12 -and !$counts[0] }
            clear { !$counts[0] -and !$counts[1] }
        }
        $stable=if($correct){$stable+1}else{0}
        if($stable -ge 3){
            $events.Add([ordered]@{marker=$marker;magenta=$counts[0];green=$counts[1]})
            return
        }
    }while($timer.ElapsedMilliseconds -lt 11000)
    throw "Expected $marker, got $counts"
}
function Start-LumenYazi {
    foreach($key in [char[]]'YAZI DOCS'){
        [LumenFileProbe]::Key($h,$proc.Id,[uint32]$key)
        Start-Sleep -Milliseconds 55
    }
    [LumenFileProbe]::Key($h,$proc.Id,13)
    Start-Sleep -Milliseconds 2200
}
function Wait-LumenPrompt([string]$path){
    $log=Get-Item "$dir/pty-*.bin"|Select-Object -First 1
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do {
        [LumenFileProbe]::Guard($h,$proc.Id)
        $stream=[IO.File]::Open($log.FullName,[IO.FileMode]::Open,[IO.FileAccess]::Read,[IO.FileShare]::ReadWrite -bor [IO.FileShare]::Delete)
        $reader=[IO.StreamReader]::new($stream)
        try{$prompt=$reader.ReadToEnd() -replace '\x1b\[[0-?]*[ -/]*[@-~]',''}
        finally{$reader.Dispose()}
        if($prompt.Trim().EndsWith("$path>")){return}
        Start-Sleep -Milliseconds 120
    }while($timer.ElapsedMilliseconds -lt 3000)
    throw "PowerShell did not return to the expected directory"
}
$si=[Diagnostics.ProcessStartInfo]::new("$Runtime/Lumen-Rune.exe")
$si.WorkingDirectory=$dir
$si.UseShellExecute=$false
$si.RedirectStandardError=$true
foreach ($arg in '--test-session','--cwd',$dir,'--runtime-dir',$Runtime){$si.ArgumentList.Add($arg)}
foreach ($name in 'TEMP','TMP'){$si.Environment[$name]="$dir/temp"}
$si.Environment['LUMEN_PLUGIN_STATE']="$dir/plugin-state"
$si.Environment['XDG_STATE_HOME']="$dir/xdg"
if($SystemOnly){$si.Environment['Path']="$env:SystemRoot\System32;$env:SystemRoot;$env:SystemRoot\System32\WindowsPowerShell\v1.0"}
$proc=[Diagnostics.Process]::Start($si)
try{
    $stderr=$proc.StandardError.ReadToEndAsync()
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do{
        Start-Sleep -Milliseconds 160
        $proc.Refresh()
        if($proc.HasExited -or $timer.ElapsedMilliseconds -gt 20000){throw 'No test window'}
        $trace=Get-Item "$dir/pty-input-*.jsonl" -ErrorAction SilentlyContinue|Select-Object -First 1
    }until($proc.MainWindowHandle -and $proc.MainWindowTitle -match 'Lumen' -and $trace.Length)
    $h=$proc.MainWindowHandle
    Add-Type -AssemblyName System.Windows.Forms
    $screen=[System.Windows.Forms.Screen]::AllScreens|Where-Object {$_.Primary -eq !$Secondary}|Select-Object -First 1
    if(!$screen){throw 'Requested screen missing'}
    [LumenFileProbe]::Place($h,$proc.Id,$screen.WorkingArea.Left+16,$screen.WorkingArea.Top+22)
    Start-Sleep -Milliseconds 2800
    Start-LumenYazi
    Wait-LumenPreview png
    foreach($state in 'clear','pdf','clear','pdf','clear','png'){
        [LumenFileProbe]::Key($h,$proc.Id,$(if($events.Count -le 3){74}else{75}))
        Wait-LumenPreview $state
    }
    [LumenFileProbe]::UpperQ($h,$proc.Id)
    Wait-LumenPreview clear
    Start-Sleep -Milliseconds 600
    if($CheckDirectory){
        Wait-LumenPrompt $dir
        Start-LumenYazi
        Wait-LumenPreview png
        [LumenFileProbe]::Key($h,$proc.Id,81)
        Wait-LumenPreview clear
        Start-Sleep -Milliseconds 600
        Wait-LumenPrompt $docs
    }
    [ordered]@{sha256=(Get-FileHash "$Runtime/Lumen-Rune.exe").Hash;directory=$CheckDirectory.IsPresent;
        systemOnly=$SystemOnly.IsPresent;privatePdf=$privatePdf;events=$events}|ConvertTo-Json -Depth 4|Set-Content "$dir/result.json"
    'PASS  Yazi pane colors, replacement and exit'
}finally{
    if(!$proc.HasExited){$proc.Kill($true);[void]$proc.WaitForExit(5000)}
    $stderr.Result | Set-Content "$dir/stderr.txt"
    $events|ConvertTo-Json|Set-Content "$dir/events.json"
    $proc.Dispose()
}

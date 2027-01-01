#requires -Version 7.2
# Observe one client pixel of an isolated Neovim fixture. No global keystrokes.
param([Parameter(Mandatory)][string]$Exe,[Parameter(Mandatory)][string]$Results,
      [string]$Runtime,[ValidateRange(8,96)][int]$Count=60,[switch]$Dense,
      [ValidateSet(1,3)][int]$NvimLines=3,[switch]$Burst,
      [ValidateRange(1,31)][int]$Passes=1,[switch]$LegacyTripleWheel,[switch]$UnderPointer,
      [switch]$Cross,[switch]$Rich,[switch]$Floating,[switch]$MixedDpi,
      [ValidateRange(3000,20000)][int]$RichIntervalUs=10000,[switch]$Forward,
      [switch]$WindowCapture)
$ErrorActionPreference='Stop'
if ($Count%2 -or !($Passes%2) -or ($Burst -and $Passes -ne 1)){
    throw 'Use an even Count, odd Passes, and just one pass for Burst'
}
if(Test-Path -LiteralPath $Results){throw 'Use an empty output path'}
$Exe=(Resolve-Path -LiteralPath $Exe).Path
if(!$Runtime){$Runtime=Split-Path -Parent $Exe}
$d=(New-Item -ItemType Directory $Results).FullName
New-Item -ItemType Directory "$d/temp"|Out-Null
'@"%LUMEN_HOME%\nvim\bin\nvim.exe" -i NONE -n -u fixture.lua' |Set-Content -Encoding ascii "$d/flow.cmd"
@'
vim.o.termguicolors=true
vim.o.wrap=false
vim.o.number=false
vim.o.mouse="a"
vim.o.mousescroll="ver:"..vim.env.LUMEN_TEST_LINES..",hor:1"
vim.o.scrolloff=0
vim.o.showmode=false
vim.o.laststatus=0
vim.o.ruler=false
local ns=vim.api.nvim_create_namespace("measure")
local marks=vim.api.nvim_create_namespace("pulse")
local function paint(group,idx,kind)
  vim.api.nvim_buf_set_extmark(0,group,idx,0,{end_col=4,hl_group=kind,priority=400})
end
vim.api.nvim_create_autocmd("VimEnter",{once=true, callback=function()
  vim.api.nvim_set_hl(0,"First",{bg="#f00000"})
  vim.api.nvim_set_hl(0,"Second",{bg="#00f000"})
  local lines={"      "}
  local msg=vim.env.LUMEN_DENSE_TEST=="1" and "中文公式与文献 A + é   " or "abc Lumen 2026   "
  for i=2,1001 do lines[i]=("    %04d   "):format(i)..msg:rep(6) end
  vim.api.nvim_buf_set_lines(0,0,-1,false,lines)
  for i=1,1000 do paint(ns,i,i%2==0 and "First" or "Second") end
  vim.keymap.set('i','<F6>',function()
    vim.fn.writefile({tostring(vim.fn.line("w0")-1),vim.fn.getline(1)}, "view.txt")
  end)
  paint(marks,0,"First")
  vim.api.nvim_create_autocmd("TextChangedI",{callback=function()
    local line=vim.api.nvim_buf_get_lines(0,0,1,false)[1]
    vim.api.nvim_buf_clear_namespace(0,marks,0,1)
    paint(marks,0,#line%2==0 and "First" or "Second")
  end})
  vim.api.nvim_win_set_cursor(0,{1,5})
  vim.cmd("startinsert!")
end})
'@|Set-Content -Encoding utf8NoBOM "$d/fixture.lua"
if ($MixedDpi){$Cross=$true}
if ($Floating){$Rich=$true}
if ($WindowCapture -and ($UnderPointer -or $Cross)){throw 'Monitor tests require screen sampling'}
# Both probes compile independently. Share one sampling implementation.
# PrintWindow timings include client readback, never compare to screen timings.
$pixelProbe=@'
    public static bool Capture;
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,uint flags);
    [DllImport("user32.dll")] static extern bool ScreenToClient(IntPtr h,ref Point p);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h,out ClientRect r);
    [StructLayout(LayoutKind.Sequential)] struct ClientRect { public int left,top,right,bottom; }
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleBitmap(IntPtr dc,int w,int h);
    [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr dc,IntPtr obj);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr obj);
    [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
    sealed class Pixels:IDisposable {
        readonly IntPtr h,screen,buffer,image,old;
        public Pixels(IntPtr h){
            this.h=h;
            screen=GetDC(IntPtr.Zero);
            if(!Capture)return;
            try{
                if(!GetClientRect(h,out ClientRect r))throw new Exception("No client area");
                buffer=CreateCompatibleDC(screen);
                image=CreateCompatibleBitmap(screen,r.right,r.bottom);
                old=SelectObject(buffer,image);
                if(old==IntPtr.Zero)throw new Exception("No capture buffer");
            }catch{Dispose();throw;}
        }
        public uint Read(Point p){
            if(!Capture)return GetPixel(screen,p.x,p.y);
            if(!ScreenToClient(h,ref p)||!PrintWindow(h,buffer,3u))throw new Exception("Window capture failed");
            var color=GetPixel(buffer,p.x,p.y);
            if(color==0xffffffff)throw new Exception("No captured pixel");
            return color;
        }
        public void Dispose(){
            if(old!=IntPtr.Zero)SelectObject(buffer,old);
            if(image!=IntPtr.Zero)DeleteObject(image);
            if(buffer!=IntPtr.Zero)DeleteDC(buffer);
            ReleaseDC(IntPtr.Zero,screen);
        }
    }
'@
if ($Cross -or $Rich) {
    . "$PSScriptRoot/workload.ps1"
    [RuneScroll]::Capture=$WindowCapture.IsPresent
    if($Rich){New-ScrollFixture $d}
}
if(!('LumenFlow' -as [type])){
Add-Type @"
using System;
using System.IO;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
public static class LumenFlow {
$pixelProbe
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] static extern uint MapVirtualKey(uint code,uint map);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h, IntPtr dc);
    [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc,int x,int y);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h,ref Point p);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out Point p);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect rect);
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int left,top,right,bottom; }
    // TrackMouseEvent can inject WM_MOUSELEAVE between synthetic mouse
    // messages when the physical pointer is on a different monitor.
    public static void Place(IntPtr h,int pid,bool underPointer,int left,int top,int right,int bottom){
        Guard(h,pid);
        int x=0,y=0;
        if(underPointer) {
            Rect r;
            if(!GetWindowRect(h,out r)) throw new Exception("No window rectangle");
            if(!GetCursorPos(out Point pos)) throw new Exception("Missing cursor");
            int w=r.right-r.left,height=r.bottom-r.top;
            x=Math.Max(left,Math.Min(pos.x-w/2,right-w));
            y=Math.Max(top,Math.Min(pos.y-height/2,bottom-height));
        }
        if(!SetWindowPos(h,new IntPtr(-1),x,y,0,0,underPointer?17u:19u))
            throw new Exception("Cannot place test window");
        checkPointer=underPointer;
    }
    static bool checkPointer;
    static void CheckPointer(IntPtr h){
        if(checkPointer && (!GetCursorPos(out Point p)||WindowFromPoint(p)!=h))
            throw new Exception("Physical pointer left test window");
    }
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int height,uint flags);
    [StructLayout(LayoutKind.Sequential)] struct Point { public int x,y; }
    static void Guard(IntPtr h, int pid){
        uint owner;
        GetWindowThreadProcessId(h,out owner);
        if (pid!=owner || GetAsyncKeyState(27)<0) throw new Exception("Window changed or Escape");
    }
    static void Key(IntPtr h,int pid,uint k){
        Guard(h,pid);
        int l=(int)(1 | (MapVirtualKey(k,0)<<16));
        if(!PostMessage(h,0x100,(IntPtr)k,(IntPtr)l)||
           !PostMessage(h,0x101,(IntPtr)k,(IntPtr)(l|unchecked((int)0xc0000000)))) throw new Exception("Post failed");
    }
    public static void Start(IntPtr h,int pid){
        foreach(uint k in new uint[]{190,220,70,76,79,87,190,67,77,68,13}) { Key(h,pid,k); Thread.Sleep(40); }
    }
    public static void Finish(IntPtr h,int pid){ Key(h,pid,117); }
    // Sustain input without waiting for a redraw. Finish() independently
    // checkpoints the editor buffer and scroll position after the burst.
    public static void Burst(IntPtr h,int pid,int n){
        double scale=GetDpiForWindow(h)/96.0;
        var pos=new Point{x=(int)(110*scale),y=(int)(105*scale)};
        var client=(IntPtr)((pos.y<<16)|pos.x);
        if(!ClientToScreen(h,ref pos))throw new Exception("No client origin");
        for(int i=0;i<n;i++){
            Key(h,pid,88);
            Thread.Sleep(2);
        }
        Thread.Sleep(100);
        for(int i=0;i<n;i++){
            Guard(h,pid);
            CheckPointer(h);
            if(!Capture && WindowFromPoint(pos)!=h)throw new Exception("Probe covered");
            if(!PostMessage(h,0x200,IntPtr.Zero,client+1)||!PostMessage(h,0x200,IntPtr.Zero,client)||
               !PostMessage(h,0x20a,(IntPtr)(-120<<16),(IntPtr)((pos.y<<16)|(pos.x&65535))))
                throw new Exception("Wheel failed");
            Thread.Sleep(4);
        }
        Thread.Sleep(250);
    }
    public static long[] Run(IntPtr h,int pid,int count,bool wheel,int passes){
        Guard(h,pid);
        double scale=GetDpiForWindow(h)/96.0;
        var p=new Point{x=(int)(19*scale),y=(int)(55*scale)};
        var move=(IntPtr)(((p.y+50)<<16)|(p.x+100));
        if(!ClientToScreen(h,ref p) || (!Capture && WindowFromPoint(p)!=h))throw new Exception("Probe needs a visible window");
        var times=new List<long>();
        using(var pixels=new Pixels(h)){
            uint color=pixels.Read(p);
            if((color&255)<180 || (color&65280)>15000)
                throw new Exception("Missing starting marker "+color.ToString("X"));
            // Reverse after each pass to stay in the same viewport and
            // exercise cache reuse. An odd pass count has a known final state.
            for(int i=0;i<count*passes;i++){
                bool reverse=(i/count)%2!=0;
                Guard(h,pid);
                if(!Capture && WindowFromPoint(p)!=h)throw new Exception("Probe covered");
                long start=Stopwatch.GetTimestamp();
                if(wheel){
                    CheckPointer(h);
                    // One pixel within the same cell. Rune drops identical mouse positions.
                    if(!PostMessage(h,0x200,IntPtr.Zero,move+1) || !PostMessage(h,0x200,IntPtr.Zero,move))
                        throw new Exception("Move failed");
                    if(!PostMessage(h,0x20a,(IntPtr)((reverse?120:-120)<<16),(IntPtr)(((p.y+50)<<16)|((p.x+100)&65535))))throw new Exception("Wheel failed");
                }else Key(h,pid,reverse?8u:88u);
                for(;;){
                    color=pixels.Read(p);
                    long us=(Stopwatch.GetTimestamp()-start)*1000000/Stopwatch.Frequency;
                    if(us>1000000)throw new Exception("Stalled at "+i+" wheel="+wheel+" color="+color.ToString("X"));
                    int r=(int)color&255,g=(int)(color>>8)&255;
                    if(i%2==0 ? g>180 && r<60 : r>180 && g<60) {times.Add(us);break;}
                }
                while((Stopwatch.GetTimestamp()-start)*1000<24*Stopwatch.Frequency) Thread.Sleep(1);
            }
            return times.ToArray();
        }
    }
}
"@
}
[LumenFlow]::Capture=$WindowCapture.IsPresent
if($WindowCapture){'PrintWindow client readback, not physical screen latency'|Set-Content "$d/capture.txt"}
function Measure-FlowTimes([long[]]$Samples){
    $s=@($Samples|Select-Object -Skip 4|Sort-Object)
    @{samplesUs=$Samples;medianUs=$s[[int][math]::Floor($s.Count*0.5)];p95Us=$s[[int][math]::Floor($s.Count*0.95)];maxUs=$s[-1];over25ms=@($s|Where-Object {$_ -gt 25000}).Count}
}
$si=[Diagnostics.ProcessStartInfo]::new($Exe)
$si.WorkingDirectory=$d
$si.UseShellExecute=$false
$si.RedirectStandardError=$true
$si.Environment["LUMEN_DENSE_TEST"]=[int]$Dense.IsPresent
$si.Environment["LUMEN_TEST_LINES"]="$NvimLines"
foreach ($arg in @('--test-session','--cwd',$d,'--runtime-dir',$Runtime)){$si.ArgumentList.Add($arg)}
if($MixedDpi){$si.ArgumentList.Add('--simulate-dpi')}
$proc=[Diagnostics.Process]::Start($si)
try {
    $stderr=$proc.StandardError.ReadToEndAsync()
    $clock=[Diagnostics.Stopwatch]::StartNew()
    do{
        Start-Sleep -Milliseconds 100
        $proc.Refresh()
        if($proc.HasExited -or $clock.ElapsedMilliseconds -gt 15000){throw 'No test window'}
        $t=Get-ChildItem "$d/pty-input-*.jsonl" |Select-Object -First 1
    } until($proc.MainWindowHandle -and $proc.MainWindowTitle -match 'Lumen' -and $t -and $t.Length)
    $h=$proc.MainWindowHandle
    if($UnderPointer){
        Add-Type -AssemblyName System.Windows.Forms
        $area=[System.Windows.Forms.Screen]::FromPoint([System.Windows.Forms.Cursor]::Position).WorkingArea
        [LumenFlow]::Place($h,$proc.Id,$true,$area.Left,$area.Top,$area.Right,$area.Bottom)
    }else{[LumenFlow]::Place($h,$proc.Id,$false,0,0,0,0)}
    Start-Sleep -Milliseconds 1200
    [LumenFlow]::Start($h,$proc.Id)
    Start-Sleep -Milliseconds 2000
    if($Cross -or $Rich){
        if($Floating){Measure-Layers $h $proc.Id $d $Exe}
        elseif($Rich){Measure-RichScrolling $h $proc.Id $d $t.FullName $Exe $RichIntervalUs $Forward.IsPresent}
        else{Measure-Monitors $h $proc.Id $d $t.FullName $Exe}
        return
    }
    if($Burst) {
        $typing=$null
        $wheel=$null
        [LumenFlow]::Burst($h,$proc.Id,$Count)
    } else {
        $typing=Measure-FlowTimes ([LumenFlow]::Run($h,$proc.Id,$Count,$false,$Passes))
        $wheel=Measure-FlowTimes ([LumenFlow]::Run($h,$proc.Id,$Count,$true,$Passes))
    }
    [LumenFlow]::Finish($h,$proc.Id)
    $clock.Restart()
    while(!(Test-Path "$d/view.txt") -and $clock.ElapsedMilliseconds -lt 2500){Start-Sleep -Milliseconds 50}
    $view=Get-Content "$d/view.txt"
    $trace=Get-Content $t.FullName -Raw
    $down=([regex]::Matches($trace,'27,91,60,54,53,')).Count
    $up=([regex]::Matches($trace,'27,91,60,54,52,')).Count
    $reports=$down+$up
    $net=if($LegacyTripleWheel){3*$Count}else{$Count}
    if($view[1].Trim() -ne ('x' * $Count) -or $reports -ne $net*$Passes -or $down-$up -ne $net -or [int]$view[0] -ne $NvimLines*$net){
        throw "Unexpected final Neovim viewport or input after $reports mouse reports"
    }
    $data=@{burst=$Burst.IsPresent;typing=$typing;wheel=$wheel;dense=$Dense.IsPresent;lines=$NvimLines;scrolled=[int]$view[0];reports=$reports;count=$Count;passes=$Passes;up=$up;down=$down;underPointer=$UnderPointer.IsPresent;exeSha256=(Get-FileHash $Exe).Hash}
    $data|ConvertTo-Json -Depth 6|Set-Content "$d/flow.json"
    if($Burst){"$d burst $Count chars, $reports reports, $($view[0]) rows";return}
    "$d type $($typing.medianUs)/$($typing.p95Us) wheel $($wheel.medianUs)/$($wheel.p95Us)"
} finally {
    if(!$proc.HasExited){$proc.Kill($true); $proc.WaitForExit()}
    $stderr.Result|Set-Content "$d/stderr.txt"
    $proc.Dispose()
}

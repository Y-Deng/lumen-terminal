# Sourced by measure-flow.ps1. Send messages only to the isolated test process.
Add-Type -AssemblyName System.Windows.Forms
if(!('RuneScroll' -as [type])){
Add-Type @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
public static class RuneScroll {
$pixelProbe
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h,ref Point p);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr h,IntPtr dc);
    [DllImport("gdi32.dll")] static extern uint GetPixel(IntPtr dc,int x,int y);
    [StructLayout(LayoutKind.Sequential)] struct Point { public int x,y; }
    public static void Guard(IntPtr h,int pid){
        uint owner;
        GetWindowThreadProcessId(h,out owner);
        if (pid!=owner || GetAsyncKeyState(27)<0) throw new Exception("Window changed or Escape");
    }
    static Point At(IntPtr h,int x,int y,int simulated=0){
        double scale=(simulated>0?simulated:GetDpiForWindow(h))/96.0;
        Point p=new Point{x=(int)(x*scale),y=(int)(y*scale)};
        if(!ClientToScreen(h,ref p)||(!Capture && WindowFromPoint(p)!=h))throw new Exception("Test area covered");
        return p;
    }
    static void Send(IntPtr h,uint m,int w,int l){
        if(!PostMessage(h,m,(IntPtr)w,(IntPtr)l)) throw new Exception("PostMessage failed");
    }
    static int XY(int x,int y){return (x&65535)|(y<<16);}
    public static void FunctionKey(IntPtr h,int pid,int n){
        Guard(h,pid);
        int l=1|((58+n)<<16);
        Send(h,0x100,111+n,l);
        Send(h,0x101,111+n,l|unchecked((int)0xc0000000));
    }
    public static long[] Toggle(IntPtr h,int pid,int n){
        Guard(h,pid);
        var control=At(h,1261,20);
        var pixel=At(h,25,53);
        double scale=GetDpiForWindow(h)/96.0;
        int client=XY((int)(1261*scale),(int)(20*scale));
        var samples=new List<long>();
        using(var pixels=new Pixels(h)){
            uint initial=pixels.Read(pixel);
            for(int i=0;i<n;i++){
                Guard(h,pid);
                if(!Capture && WindowFromPoint(control)!=h) throw new Exception("Button covered");
                Send(h,0x200,0,client+1);
                Send(h,0x200,0,client);
                Thread.Sleep(10);
                long start=Stopwatch.GetTimestamp();
                Send(h,0x201,1,client);
                Send(h,0x202,0,client);
                while(true){
                    Guard(h,pid);
                    uint current=pixels.Read(pixel);
                    long us=(Stopwatch.GetTimestamp()-start)*1000000/Stopwatch.Frequency;
                    if(us>1300000)throw new Exception("Float did not toggle at "+i);
                    if((initial==current)==(i%2==1)){samples.Add(us);break;}
                }
                Thread.Sleep(i==0?1450:105);
            }
        }
        return samples.ToArray();
    }
    public static int[] Origin(IntPtr h,int pid){
        Guard(h,pid);
        var a=At(h,0,0); var b=At(h,1100,720);
        return new int[]{a.x,a.y,b.x-a.x,b.y-a.y};
    }
    // Fixed-rate wheel delivery independent of redraw. Observe the winbar
    // colour that the editor updates only on real WinScrolled events.
    public static long[][] Sweep(IntPtr h,int pid,int direction,int count,int period){
        Guard(h,pid);
        var p=At(h,25,53);
        var target=At(h,210,182);
        double scale=GetDpiForWindow(h)/96.0;
        int client=XY((int)(210*scale),(int)(182*scale));
        var seen=new List<long>(); var sent=new List<long>();var colors=new List<long>();
        using(var pixels=new Pixels(h)){
            uint color=pixels.Read(p);
            colors.Add(color);
            var clock=Stopwatch.StartNew();
            void Wheel(long us){
                Guard(h,pid);
                if(!Capture && WindowFromPoint(target)!=h)throw new Exception("Test window covered");
                Send(h,0x200,0,client+1);
                Send(h,0x200,0,client);
                int dir=direction!=0?direction:((sent.Count/24)%2==0?-1:1);
                Send(h,0x20a,(dir*120)<<16,XY(target.x,target.y));
                sent.Add(us);
            }
            // PrintWindow can take longer than one input period. Keep the
            // posting clock independent from synchronous frame readbacks.
            using var stop=new CancellationTokenSource();
            var post=Capture?System.Threading.Tasks.Task.Run(()=>{
                while(!stop.IsCancellationRequested && sent.Count<count){
                    var now=clock.ElapsedTicks*1000000/Stopwatch.Frequency;
                    var left=sent.Count*period-now;
                    if(left<=0)Wheel(now);
                    else if(left>2000)Thread.Sleep(1);
                    else Thread.SpinWait(400);
                }
            }):null;
            try{
                for(;;){
                    Guard(h,pid);
                    long us=clock.ElapsedTicks*1000000/Stopwatch.Frequency;
                    if(post==null && sent.Count<count && us>=sent.Count*period)Wheel(us);
                    uint cur=pixels.Read(p);
                    if(cur!=color){
                        colors.Add(cur);
                        seen.Add(clock.ElapsedTicks*1000000/Stopwatch.Frequency);
                        color=cur;
                    }
                    if(us>=(count-1)*period+190000)break;
                }
            }finally{
                stop.Cancel();
                post?.GetAwaiter().GetResult();
            }
        }
        return new long[][]{sent.ToArray(),seen.ToArray(),colors.ToArray()};
    }
    public static int Cross(IntPtr h,int pid,int n,int simulated){
        Point p=At(h,110,105,simulated),q=At(h,290,165,simulated);
        for(int i=0;i<n;i++){
            Guard(h,pid);
            var pos=(i%2==0)?p:q;
            // Intentionally no WM_MOUSEMOVE between leave and wheel.
            Send(h,0x2a3,0,0);
            Send(h,0x20a,-120<<16,XY(pos.x,pos.y));
            Thread.Sleep(12);
        }
        return p.x;
    }
}
"@
}
function Measure-Monitors($h,$owner,$dir,$trace,$bin){
    $screens=@([System.Windows.Forms.Screen]::AllScreens|Sort-Object { $_.Bounds.Left })
    if($screens.Count -lt 2){throw "Two monitors required"}
    $timeline=@()
    $sequence=if($MixedDpi){96,120,144,96,144,120,96,96}else{0,0,0,0}
    foreach($dpi in $sequence){
        $idx=$timeline.Count%2
        $area=$screens[$idx].WorkingArea
        [RuneScroll]::Guard($h,$owner)
        if(![LumenFlow]::SetWindowPos($h,[IntPtr]::new(-1),$area.Left+80,$area.Top+80,0,0,17)){throw "Move failed"}
        Start-Sleep -Milliseconds 400
        if($dpi){
            [RuneScroll]::FunctionKey($h,$owner,1+($dpi-96)/24)
            Start-Sleep -Milliseconds 450
        }
        $before=([regex]::Matches((Get-Content -LiteralPath $trace -Raw),'27,91,60,54,53,')).Count
        $x=[RuneScroll]::Cross($h,$owner,16,$dpi)
        Start-Sleep -Milliseconds 300
        $packets=@(Get-Content -LiteralPath $trace|Where-Object {$_ -match '27,91,60,54,53,'})
        $positions=@(foreach($p in $packets|Select-Object -Skip $before){[Text.Encoding]::ASCII.GetString([byte[]](ConvertFrom-Json $p).bytes).Substring(6).TrimEnd('M')})
        $timeline+=@{x=$x;sent=16;delivered=$packets.Count-$before;cells=$positions;simulatedDpi=$dpi}
    }
    [LumenFlow]::Finish($h,$owner)
    Start-Sleep -Milliseconds 300
    $view=Get-Content "$dir/view.txt"
    $data=@{exeSha256=(Get-FileHash $bin).Hash;legs=$timeline;rows=[int]$view[0]}
    $data|ConvertTo-Json -Depth 6|Set-Content "$dir/cross.json"
    "$dir cross $($timeline.delivered -join ',') rows $($data.rows)"
    foreach($leg in $timeline){
        if($leg.delivered -ne 16 -or ($leg.cells -join ',') -ne ((@('12;3','32;6')*8) -join ',')){throw "Lost or misdirected wheel"}
    }
    if($data.rows -ne 48*$sequence.Count){throw "Neovim scroll mismatch"}
}

function New-ScrollFixture($dir){
    Add-Type -AssemblyName System.Drawing
    '@nvim --startuptime startup.log --cmd "luafile observe.lua" -c "luafile fixture.lua" long.md'|Set-Content -Encoding ascii "$dir/flow.cmd"
    @'
_G.preview_pids={}
vim.api.nvim_create_autocmd("User",{pattern="LumenPreviewReady",callback=function(ev)
  table.insert(_G.preview_pids,ev.data.pid)
end})
'@|Set-Content -Encoding utf8NoBOM "$dir/observe.lua"
    # Locally generated test charts exercise the actual image helper.
    for($i=0;$i -lt 24;$i++){
        $b=[Drawing.Bitmap]::new(720,216)
        $g=[Drawing.Graphics]::FromImage($b)
        try{
            $g.Clear([Drawing.Color]::FromArgb(20,34,51))
            foreach($j in 1..35){
                $height=[int](90+65*[math]::Sin(($j+$i)*0.29))
                $g.FillRectangle([Drawing.Brushes]::MediumTurquoise,$j*19,190-$height,14,$height)
            }
            $g.DrawString("Lumen   /   dataset $i",[Drawing.SystemFonts]::CaptionFont,[Drawing.Brushes]::White,12,8)
            $b.Save("$dir/chart-$i.png",[Drawing.Imaging.ImageFormat]::Png)
        }finally{$g.Dispose();$b.Dispose()}
    }
    $lines=@('实验记录   ·   终端富媒体测试','')
    foreach($i in 1..240){
        $j=$i%24
        $lines+=@(
            ("第 {0:D3} 组  /  Observations and fitted curves" -f $i),
            ('比较 $x_{'+$j+'} = \alpha + \beta$ 与 $\pi^{+}\pi^{-}$ 的测量结果。'),
            'The shaded band represents uncertainty. 统计区间按原始样本划分。',
            ('$$\int_0^1 x^{'+$j+'}\,dx = \frac{1}{'+($j+1)+'}$$'),
            'Below is the corresponding histogram.',
            "![sample $j](chart-$j.png)",
            '在相同标度下，分式 $\frac{z_1}{z_1+z_2}$ 与 $M_h^2$ 均为行内公式。',
            '重复测量保留每个区间的真实行号，便于验证图文位置。',
            'A short line after the figure.',
            ''
        )
    }
    $lines|Set-Content -Encoding utf8NoBOM "$dir/long.md"
    @'
local api=vim.api
local trail={}
local started=vim.uv.hrtime()
-- Measure editor scheduling from the first -c command, including VimEnter.
local cold={maxGap=0,ticks=0,stalls={},afterEnter=0}
api.nvim_create_autocmd("VimEnter",{once=true,callback=function() cold.enter=math.floor((vim.uv.hrtime()-started)/1000) end})
local previous=started
local pulse=assert(vim.uv.new_timer())
pulse:start(5,5,vim.schedule_wrap(function()
  if pulse:is_closing() then return end
  local now=vim.uv.hrtime()
  local gap=math.floor((now-previous)/1000)
  if gap>25000 then table.insert(cold.stalls,{math.floor((previous-started)/1000),gap}) end
  if cold.ticks>0 then cold.afterEnter=math.max(cold.afterEnter,gap) end
  cold.maxGap=math.max(cold.maxGap,gap)
  previous=now
  cold.ticks=cold.ticks+1
  if now-started>1600000000 then pulse:stop();pulse:close() end
end))
local ui_send=api.nvim_ui_send
local vector_rows,pictures=0,0
local jump,recovered
api.nvim_ui_send=function(data)
  local now=math.floor((vim.uv.hrtime()-started)/1000)
  local encoded=data:match("^\27%]777;lumen;([%w/=+]+)\7$")
  if encoded then
    vector_rows,pictures=0,0
    local frame=vim.json.decode(vim.base64.decode(encoded))
    for _,item in ipairs(frame.items) do
      local asset=item.image and frame.images[item.image+1] or item.source or ""
      if item.kind=="math" and asset:sub(23,24)=="V7" then vector_rows=vector_rows+1 end
      if item.kind=="image" then cold.image=cold.image or now;pictures=pictures+1 end
      if item.kind=="math" then cold.math=cold.math or now end
    end
    if cold.math and cold.image then cold.mixed=cold.mixed or now end
    if jump and not recovered and pictures>0 and vector_rows>0 and vim.fn.line("w0")>=1750 then
      recovered=now-jump
    end
  end
  return ui_send(data)
end
local spawns={}
local system=vim.system
vim.system=function(argv,...)
  local t=vim.uv.hrtime()
  local result=system(argv,...)
  spawns[#spawns+1]={math.floor((t-started)/1000),math.floor((vim.uv.hrtime()-t)/1000),result.pid}
  return result
end
local function stamp()
  local view=vim.fn.winsaveview()
  trail[#trail+1]={math.floor((vim.uv.hrtime()-started)/1000),view.topline,view.topfill}
  vim.wo.winbar=('%s%s%s'):format('%#Scroll'..(#trail%32)..'#','          ','%*  Lumen   /   long.md')
end
vim.defer_fn(function()
  vim.o.mouse='a'
  vim.o.mousescroll='ver:3,hor:1'
  vim.o.scrolloff=0
  vim.o.smoothscroll=false
  for i=0,31 do
    api.nvim_set_hl(0,'Scroll'..i,{bg=('#%02x%02x%02x'):format(40+i*6,180-i*4,150+i*3)})
  end
  stamp()
  api.nvim_create_autocmd('WinScrolled',{buffer=0,callback=stamp})
  vim.keymap.set('n','<F7>',function()
    jump=math.floor((vim.uv.hrtime()-started)/1000)
    api.nvim_win_set_cursor(0,{1803,0})
    vim.cmd('normal! zt')
  end)
  vim.keymap.set('n','<F8>',function() vim.cmd('qa!') end)
  vim.keymap.set('n','<F6>',function()
    local ns=api.nvim_get_namespaces()
    local function marks(name)
      return #api.nvim_buf_get_extmarks(0,ns[name],0,-1,{})
    end
    vim.fn.writefile({vim.json.encode({changes=trail,pids=_G.preview_pids,cold=cold,spawns=spawns,lines=api.nvim_buf_line_count(0),slots=marks('lumen.rich'),vectors=vector_rows,
      pictures=pictures,recoveredUs=recovered,rows=marks('lumen.rows'),errors=#vim.diagnostic.get(0,{namespace=ns['lumen.errors']})})},'view.json')
  end)
  vim.fn.writefile({'ok'},'ready.txt')
end,900)
'@|Set-Content -Encoding utf8NoBOM "$dir/fixture.lua"
}
function Save-TestScreen($h,$owner,$file){
    $a=[RuneScroll]::Origin($h,$owner)
    $b=[Drawing.Bitmap]::new($a[2],$a[3])
    $g=[Drawing.Graphics]::FromImage($b)
    try{
        if([RuneScroll]::Capture){
            $dc=$g.GetHdc()
            try{if(![RuneScroll]::PrintWindow($h,$dc,3)){throw 'Cannot capture test client'}}
            finally{$g.ReleaseHdc($dc)}
        }else{$g.CopyFromScreen($a[0],$a[1],0,0,$b.Size)}
        $b.Save($file,[Drawing.Imaging.ImageFormat]::Png)
    }finally{$g.Dispose();$b.Dispose()}
}
function Measure-Layers($h,$owner,$dir,$bin){
    Start-Sleep -Milliseconds 3400
    if(!(Test-Path "$dir/ready.txt")){throw 'No Neovim fixture'}
    $samples=[RuneScroll]::Toggle($h,$owner,44)
    $hide=for($i=1;$i -lt 44;$i+=2){$samples[$i]}
    $show=for($i=0;$i -lt 44;$i+=2){$samples[$i]}
    $timing=@{show=Measure-FlowTimes $show;hide=Measure-FlowTimes $hide;exeSha256=(Get-FileHash $bin).Hash}
    $timing|ConvertTo-Json -Depth 5|Set-Content "$dir/layers.json"
    "show $($timing.show.medianUs) hide $($timing.hide.medianUs) p95 $($timing.hide.p95Us)"
    Save-TestScreen $h $owner "$dir/uncovered.png"
}
function Measure-RichScrolling($h,$owner,$dir,$trace,$bin,$interval=10000,$forwardOnly=$false){
    Start-Sleep -Milliseconds 3600
    Save-TestScreen $h $owner "$dir/before.png"
    if(!(Test-Path "$dir/ready.txt")){throw "Neovim fixture did not start"}
    $runs=@()
    [void][RuneScroll]::Sweep($h,$owner,-1,36,16000)
    Start-Sleep -Milliseconds 1100
    # Reverse 11 times or sweep straight through unseen pages. Same input count.
    $direction=if($forwardOnly){-1}else{0}
    $burst=[RuneScroll]::Sweep($h,$owner,$direction,288,$interval)
    $continuous=@{sent=$burst[0];seen=$burst[1];colors=$burst[2]}
    foreach($step in 0..1){
        $direction=if($step%2){1}else{-1}
        $sample=[RuneScroll]::Sweep($h,$owner,$direction,24,10000)
        $runs+=@{direction=$direction;sent=$sample[0];seen=$sample[1];colors=$sample[2]}
        if($step -eq 0){Save-TestScreen $h $owner "$dir/forward.png"}
        if($step -eq 1){Save-TestScreen $h $owner "$dir/reverse.png"}
    }
    Start-Sleep -Milliseconds 950
    [LumenFlow]::Finish($h,$owner)
    Start-Sleep -Milliseconds 450
    Save-TestScreen $h $owner "$dir/after.png"
    $view=Get-Content "$dir/view.json" -Raw|ConvertFrom-Json
    $traceText=Get-Content -LiteralPath $trace -Raw
    $up=([regex]::Matches($traceText,'27,91,60,54,52,')).Count
    $down=([regex]::Matches($traceText,'27,91,60,54,53,')).Count
    [RuneScroll]::FunctionKey($h,$owner,7)
    Start-Sleep -Milliseconds 1950
    Save-TestScreen $h $owner "$dir/far.png"
    [LumenFlow]::Finish($h,$owner)
    Start-Sleep -Milliseconds 300
    $far=Get-Content "$dir/view.json" -Raw|ConvertFrom-Json
    [RuneScroll]::FunctionKey($h,$owner,8)
    Start-Sleep -Milliseconds 1100
    $workers=@($far.spawns | ForEach-Object {$_[2]}) + @($far.pids)
    $live=@($workers | ForEach-Object {if($_){Get-Process -Id $_ -ErrorAction SilentlyContinue |Where-Object {$_.ProcessName -eq "lumen-preview"}}})
    $data=@{exeSha256=(Get-FileHash $bin).Hash;up=$up;down=$down;passes=$runs;continuous=$continuous;editor=$view;farLine=$far.changes[-1][1];farSlots=$far.slots;farVectors=$far.vectors;farErrors=$far.errors;liveWorkers=$live.Count;workers=$workers.Count}
    $data.intervalUs=$interval
    $data.forwardOnly=$forwardOnly
    $data.farPictures=$far.pictures
    $data.recoveredUs=$far.recoveredUs
    $data|ConvertTo-Json -Depth 8|Set-Content "$dir/rich.json"
    $vectorMode=(Test-Path (Join-Path (Split-Path $bin) 'third-party/rune-lcode.json')) -and !$env:LUMEN_RASTER_ONLY
    if($vectorMode){
        if(!$data.farVectors -or !$view.vectors){throw 'Missing visible Typst vectors'}
        if(!$data.farPictures -or !$data.recoveredUs){throw 'Missing picture or no mixed frame after the far jump'}
    }elseif(!$data.farSlots -or !$view.slots){throw 'Missing inline math anchors'}
    if($data.farLine -lt 1750 -or $data.farErrors -or $data.liveWorkers){throw 'Far navigation or process cleanup failed'}
    "up $up down $down visible $($runs.seen.Count) changes $($view.changes.Count) marks $($view.slots) rows $($view.rows) errors $($view.errors)"
    $expectedUp=if($forwardOnly){24}else{168}
    if($up -ne $expectedUp -or $down -ne (372-$expectedUp) -or !$view.cold.mixed -or $view.lines -ne 2402 -or !$view.rows -or $view.errors -ne 0 -or $burst[1].Count -lt 10 -or @($runs|Where-Object {$_.seen.Count -lt 1}).Count){throw 'Missing wheel reports, preview content or onscreen changes'}
}

if (!('LumenPluginTestKey' -as [type])) {
    Add-Type @'
using System.Runtime.InteropServices;
public static class LumenPluginTestKey {
    [DllImport("user32.dll")] public static extern bool SetWindowPos(System.IntPtr wnd, System.IntPtr after, int x, int y, int width, int height, uint flags);
    [DllImport("user32.dll")] public static extern bool IsIconic(System.IntPtr wnd);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(System.IntPtr wnd);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(System.IntPtr wnd, out uint pid);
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
    $start.Environment[$probeName]='1'
    if($probeName -eq 'LUMEN_RUNE_GUI_PROBE' -and !$ProcessView){$start.Environment['LUMEN_GUI_ONLY']='1'}
    $start.Environment['TEMP']="$d\temp"
    $start.Environment['TMP']="$d\temp"
    foreach ($arg in $Options) {$start.ArgumentList.Add($arg)}
    $p=[Diagnostics.Process]::Start($start)
    try {
        $stderr=$p.StandardError.ReadToEndAsync()
        $stdout=$p.StandardOutput.ReadToEndAsync()
        $clock=[Diagnostics.Stopwatch]::StartNew()
        $next=2600
        while (!$p.WaitForExit(60)) {
            if($Name -eq 'gui' -and $probeName -eq 'LUMEN_RUNE_GUI_PROBE' -and $clock.ElapsedMilliseconds -ge $next){
                $p.Refresh()
                $hw=$p.MainWindowHandle
                [uint32]$owner=0
                $next+=1800
                if($hw -ne [IntPtr]::Zero -and [LumenPluginTestKey]::GetWindowThreadProcessId($hw,[ref]$owner) -and $owner -eq $p.Id){
                    $iconic=[LumenPluginTestKey]::IsIconic($hw)
                    $visible=[LumenPluginTestKey]::IsWindowVisible($hw)
                    if(!$iconic -and $visible){
                        $ok=[LumenPluginTestKey]::SetWindowPos($hw,[IntPtr]::Zero,0,0,(1220+($next%3600)/18),860,22)
                        "resize $next $ok"|Add-Content -LiteralPath "$d/window.log"
                    }else{"iconic=$iconic visible=$visible"|Add-Content -LiteralPath "$d/window.log"}
                }else{"await window"|Add-Content -LiteralPath "$d/window.log"}
            }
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

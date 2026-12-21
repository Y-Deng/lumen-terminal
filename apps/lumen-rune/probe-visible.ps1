param([Parameter(Mandatory)][int]$TestPid)
$ErrorActionPreference='Stop'
$p=Get-Process -Id $TestPid
if($p.ProcessName -ne 'Lumen-Rune'){throw 'Unexpected test host'}
Add-Type -Name Probe -Namespace Rune -MemberDefinition '
    [System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool SetWindowPos(System.IntPtr h,System.IntPtr after,int x,int y,int w,int height,uint flags);
    [System.Runtime.InteropServices.DllImport("user32.dll")] public static extern bool InvalidateRect(System.IntPtr h,System.IntPtr r,bool b);
    [System.Runtime.InteropServices.DllImport("user32.dll")] public static extern short GetAsyncKeyState(int k);'
$placed=$false
while(!$p.HasExited){
    $p.Refresh()
    if([Rune.Probe]::GetAsyncKeyState(27) -lt 0){$p.Kill($true);break}
    if($p.MainWindowHandle -and $p.MainWindowTitle -match 'Lumen'){
        if(!$placed){$placed=[Rune.Probe]::SetWindowPos($p.MainWindowHandle,[IntPtr]::new(-1),0,0,0,0,19)}
        [void][Rune.Probe]::InvalidateRect($p.MainWindowHandle,[IntPtr]::Zero,$false)
    }
    Start-Sleep -Milliseconds 120
}

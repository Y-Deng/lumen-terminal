#requires -Version 7.2
# Compare Explorer's icon frames with the two HICONs of an isolated Rune window.
param(
    [Parameter(Mandatory)][string]$RuneDir,
    [Parameter(Mandatory)][string]$Results
)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath "$RuneDir/Lumen-Rune.exe").Path
if (Test-Path -LiteralPath $Results) { throw "Use a fresh results directory." }
$dir = (New-Item -ItemType Directory -Path $Results).FullName
if (!('Lumen.IconWin32' -as [type])) {
    Add-Type -Namespace Lumen -Name IconWin32 -MemberDefinition '
    [DllImport("user32.dll", EntryPoint="PrivateExtractIconsW", CharSet=CharSet.Unicode)]
    public static extern uint Extract(string path, int index, int cx, int cy, out IntPtr icon, out uint id, uint count, uint flags);
    [DllImport("user32.dll")] public static extern bool DestroyIcon(IntPtr icon);
    [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int key);
    [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeoutW(IntPtr hwnd, uint msg, IntPtr param, IntPtr arg, uint flags, uint ms, out IntPtr result);'
}
function Save-LumenIcon([IntPtr]$Handle, [string]$Name, [int]$Size) {
    if (!$Handle) { throw "Missing icon $Name" }
    $icon = [Drawing.Icon]::FromHandle($Handle)
    try {
        if ($icon.Width -ne $Size -or $icon.Height -ne $Size) { throw "$Name size $($icon.Size), expected $Size" }
        $bmp = $icon.ToBitmap()
        try {
            if ($bmp.GetPixel(0, 0).A -gt 8 -or $bmp.GetPixel(($Size/2), ($Size/2)).A -lt 240) { throw "Bad alpha for $Name" }
            $bmp.Save("$dir/$Name.png", [Drawing.Imaging.ImageFormat]::Png)
        } finally { $bmp.Dispose() }
    } finally { $icon.Dispose() }
    (Get-FileHash -LiteralPath "$dir/$Name.png").Hash
}
$digests = @{}
$resourceIds = [Collections.Generic.HashSet[uint32]]::new()
foreach ($size in 16,20,24,32,40,48,64,96,128,256) {
    $h = [IntPtr]::Zero
    $id = [uint32]0
    if ([Lumen.IconWin32]::Extract($exe, 0, $size, $size, [ref]$h, [ref]$id, 1, 0) -ne 1) {
        throw "No $size px icon in $exe"
    }
    try {
        # The shell can silently resize a different frame when a size is missing.
        if (!$resourceIds.Add($id)) { throw "Duplicate frame at $size px" }
        $digests[$size] = Save-LumenIcon $h "exe-$size" $size
    }
    finally { [void][Lumen.IconWin32]::DestroyIcon($h) }
}

$version = (Get-Item -LiteralPath $exe).VersionInfo
if ($version.FileDescription -ne 'Lumen Rune' -or !$version.ProductVersion) {
    throw "Missing Windows version metadata"
}

$info = [Diagnostics.ProcessStartInfo]::new($exe)
$info.WorkingDirectory = $dir
$info.UseShellExecute = $false
$info.WindowStyle = 'Hidden'
foreach ($arg in '--test-session', '--cwd', $dir) { $info.ArgumentList.Add($arg) }
$p = [Diagnostics.Process]::Start($info)
try {
    $deadline = [DateTime]::UtcNow.AddSeconds(15)
    do {
        if ($p.HasExited -or [DateTime]::UtcNow -ge $deadline) { throw "No Rune window" }
        if ([Lumen.IconWin32]::GetAsyncKeyState(27) -lt 0) { throw "Cancelled by Escape" }
        Start-Sleep -Milliseconds 80
        $p.Refresh()
    } until ($p.MainWindowHandle -and $p.MainWindowTitle -match 'Lumen')
    foreach ($slot in 0, 1) {
        $h = [IntPtr]::Zero
        $size = @(32, 128)[$slot]
        # WM_GETICON returns a borrowed handle. The window owns it.
        if (![Lumen.IconWin32]::SendMessageTimeoutW($p.MainWindowHandle, 0x7F, $slot, 0, 2, 2500, [ref]$h)) {
            throw "WM_GETICON timeout"
        }
        if ((Save-LumenIcon $h "window-$size" $size) -ne $digests[$size]) {
            throw "Window and executable icons differ at $size px"
        }
    }
    [ordered]@{
        version = $version.ProductVersion
        executableSha256 = (Get-FileHash -LiteralPath $exe).Hash
        distinctResources = $resourceIds.Count
        shellSizes = @($digests.Keys | Sort-Object)
        windowMatches = @(32,128)
    } | ConvertTo-Json | Tee-Object -FilePath "$dir/icons.json"
} finally {
    if (!$p.HasExited -and (!$p.CloseMainWindow() -or !$p.WaitForExit(3000))) { $p.Kill($true) }
    $p.Dispose()
}

param([string]$Node, [string]$Producer, [string]$Protocol, [string]$Cli, [string]$Png, [string]$Events)
# Fresh Windows ConPTY consoles may not have VT output processing enabled.
# This affects only this test pane, never a user profile or terminal settings.
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class LumenTestConsole {
    [DllImport("kernel32.dll")] static extern IntPtr GetStdHandle(int id);
    [DllImport("kernel32.dll")] static extern bool GetConsoleMode(IntPtr h, out uint mode);
    [DllImport("kernel32.dll")] static extern bool SetConsoleMode(IntPtr h, uint mode);
    public static void Enable() {
        var h=GetStdHandle(-11); uint mode;
        if (!GetConsoleMode(h, out mode) || !SetConsoleMode(h, mode | 4))
            throw new Exception("Could not enable test-pane VT processing");
    }
}
'@
[LumenTestConsole]::Enable()
& $Node $Producer $Protocol $Cli $Png $Events

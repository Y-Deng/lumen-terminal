#requires -Version 7.2
# Send input only to a newly spawned test window. Never inject system keys.
param([Parameter(Mandatory)][string]$RuneDir,[Parameter(Mandatory)][string]$Results)
$ErrorActionPreference="Stop"
$out=(Resolve-Path -LiteralPath $RuneDir).Path
if(Test-Path -LiteralPath $Results){throw "Use a new results directory"}
$dir=(New-Item -ItemType Directory -Path $Results).FullName
if (!('RuneImeInput' -as [type])) {
Add-Type -TypeDefinition @'
using System;
using System.Threading;
using System.Runtime.InteropServices;
public static class RuneImeInput{
 [DllImport("user32.dll")] static extern int GetWindowThreadProcessId(IntPtr h, out int p);
 [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
 [DllImport("user32.dll")] static extern uint MapVirtualKey(uint key, uint map);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll",EntryPoint="PostMessageW")] static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
 public static int Guard(IntPtr h,int pid){
    int owner;
    int tid=GetWindowThreadProcessId(h,out owner);
    if(owner!=pid || GetAsyncKeyState(27)<0)throw new Exception("Window changed or Escape");
    return tid;
 }
 public static void Unicode(IntPtr h,int pid,uint msg,string text){
   foreach(char ch in text){
    Guard(h,pid);
    if(!PostMessage(h,msg,(IntPtr)ch,(IntPtr)1)) throw new Exception("character rejected");
    Thread.Sleep(35);
   }
 }
 public static void Type(IntPtr h,int pid,string s){
  foreach(char k in s){
   Guard(h,pid);
   int l=(int)(1|(MapVirtualKey(k,0)<<16));
   if(!PostMessage(h,0x100,(IntPtr)k,(IntPtr)l))throw new Exception("Key down");
   Thread.Sleep(30);
   if(!PostMessage(h,0x101,(IntPtr)k,(IntPtr)(l|unchecked((int)0xc0000000))))throw new Exception("Key failed");
   Thread.Sleep(120);
  }
 }
}
'@
}
$si=[Diagnostics.ProcessStartInfo]::new("$out/Lumen-Rune.exe")
$si.WorkingDirectory=$dir
$si.UseShellExecute=$false
$si.RedirectStandardError=$true
foreach ($arg in @('--test-session','--cwd',$dir,'--runtime-dir',"$out")){$si.ArgumentList.Add($arg)}
$proc=[Diagnostics.Process]::Start($si)
try{
  $err=$proc.StandardError.ReadToEndAsync()
  $sw=[Diagnostics.Stopwatch]::StartNew()
  do { Start-Sleep -Milliseconds 50;$proc.Refresh()
       if ($proc.HasExited -or $sw.ElapsedMilliseconds -gt 15000){throw "Failed startup"}
  }until ($proc.MainWindowHandle -and $proc.MainWindowTitle -match 'Lumen' -and (Get-ChildItem -LiteralPath $dir -Filter 'pty-input-*.jsonl'))
  $h=$proc.MainWindowHandle
  Start-Sleep -Milliseconds 1300
  $focused=[RuneImeInput]::GetForegroundWindow() -eq $h
  [RuneImeInput]::Type($h,$proc.Id,'A B')
  [RuneImeInput]::Unicode($h,$proc.Id,0x102,'中文')
  [RuneImeInput]::Unicode($h,$proc.Id,0x10d,([string][char]0))
  [RuneImeInput]::Unicode($h,$proc.Id,0x286,'测试人人𠀋')
  [RuneImeInput]::Unicode($h,$proc.Id,0x10e,([string][char]0))
  Start-Sleep -Milliseconds 400
  $focused=$focused -and [RuneImeInput]::GetForegroundWindow() -eq $h
  [RuneImeInput]::Type($h,$proc.Id,'C D')
  Start-Sleep -Milliseconds 700
  $lines=Get-Content "$dir/pty-input-*.jsonl"|ConvertFrom-Json
  $data=[Collections.Generic.List[byte]]::new()
  foreach($line in $lines){if($line.bytes[0] -ne 27){$data.AddRange([byte[]]($line.bytes))}}
  $text=[Text.Encoding]::UTF8.GetString($data.ToArray())
  if($text -cne "a b中文测试人人𠀋c d"){throw "Unexpected typed text $text"}
  @{sample=$text;foreground=$focused;plainKey=$true;wm_char='中文';wm_ime_char='测试人人𠀋';exe=(Get-FileHash "$out/Lumen-Rune.exe").Hash;nativeCompositionSelection=$false}|ConvertTo-Json|Tee-Object -FilePath "$dir/ime-messages.json"
}finally{
  if(!$proc.HasExited){$proc.Kill($true); [void]$proc.WaitForExit(5000)}
  $err.Result | Set-Content "$dir/stderr.txt"
  $proc.Dispose()
}

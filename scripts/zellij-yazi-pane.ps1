param([string]$Yazi,[string]$Image,[string]$Protocol,[string]$Config,[string]$Cache,[string]$Report)
$env:YAZI_CONFIG_HOME=$Config
$env:YAZI_CACHE_HOME=$Cache
$env:YAZI_FILE_ONE='C:/Program Files/Git/usr/bin/file.exe'
if ($Protocol -eq 'kitty') {
    $env:TERM='xterm-kitty'
    $env:TERM_PROGRAM='kitty'
    $env:KITTY_WINDOW_ID='1'
} else {
    $env:TERM='xterm-256color'
    $env:TERM_PROGRAM='Lumen'
    Remove-Item Env:KITTY_WINDOW_ID -ErrorAction SilentlyContinue
}
& (Join-Path (Split-Path $Yazi) 'ya.exe') env | Out-File -Encoding utf8 $Report
& $Yazi $Image

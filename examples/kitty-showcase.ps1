# Standard Kitty protocol only. Run inside Lumen; Q exits and restores colors.
param([string]$ReadyFile = '')
$esc = [string][char]27
function Out-VT([string]$value) { [Console]::Write($value) }
function Kitty([string]$header, [byte[]]$pixels) {
    $payload = if ($null -ne $pixels) { ';' + [Convert]::ToBase64String($pixels) } else { '' }
    Out-VT ($esc + '_G' + $header + $payload + $esc + '\')
}
function At([int]$row, [int]$col, [string]$text = '') { Out-VT ($esc + "[$row;${col}H" + $text) }
$changedPalette = $false
try {
    Out-VT ($esc + '[?1049h' + $esc + '[?25l' + $esc + '[0m' + $esc + '[2J')
    At 1 3 'LUMEN 0.4 / Kitty graphics'
    At 3 3 'z=-1: image under text'
    At 3 33 'z < -2^30: under cell background'
    At 4 3
    Kitty 'a=T,i=101,f=24,s=2,v=1,c=22,r=4,C=1,z=-1,q=2' ([byte[]](255,0,0,255,0,0))
    At 4 3 ($esc + '[38;2;255;255;255m' + [char]0x2588 + ' TEXT ABOVE IMAGE' + $esc + '[0m')
    At 4 33
    Kitty 'a=T,i=102,f=24,s=2,v=1,c=22,r=4,C=1,z=-1073741825,q=2' ([byte[]](0,255,0,0,255,0))
    At 4 33 ($esc + '[48;2;0;0;255m' + ' BLUE CELL BACKGROUND ' + $esc + '[0m')
    At 9 3 'f=8: ANSI palette + theme foreground/background'
    Out-VT ($esc + ']4;1;#ff0000' + $esc + '\')
    At 10 3
    Kitty 'a=T,i=103,f=8,s=8,v=1,c=40,r=3,C=1,q=2' ([byte[]](1,2,3,4,248,249,252,253))
    At 14 3 'a=f / a=a: terminal-driven animation'
    At 15 3
    Kitty 'a=T,i=104,f=24,s=2,v=1,c=22,r=4,C=1,q=2' ([byte[]](255,0,0,255,0,0))
    Kitty 'a=f,i=104,f=24,s=2,v=1,z=350,q=2' ([byte[]](255,170,0,255,170,0))
    Kitty 'a=f,i=104,f=24,s=2,v=1,z=350,q=2' ([byte[]](0,210,255,0,210,255))
    Kitty 'a=f,i=104,f=24,s=2,v=1,z=350,q=2' ([byte[]](170,80,255,170,80,255))
    Kitty 'a=a,i=104,s=3,v=1,q=2'
    At 21 3 'T: change palette | P: pause | R: resume | Q: quit'
    if ($ReadyFile) { [IO.File]::WriteAllText($ReadyFile, "ready $([Console]::WindowWidth) $([Console]::WindowHeight)") }
    while ($true) {
        $key = [Console]::ReadKey($true).KeyChar
        if ($key -eq 'q') { break }
        if ($key -eq 'p') { Kitty 'a=a,i=104,s=1,c=2,q=2' }
        if ($key -eq 'r') { Kitty 'a=a,i=104,s=3,v=1,q=2' }
        if ($key -eq 't') {
            $changedPalette = -not $changedPalette
            $color = if ($changedPalette) { '#ff00ff' } else { '#ff0000' }
            Out-VT ($esc + ']4;1;' + $color + $esc + '\')
        }
    }
} finally {
    Kitty 'a=d,d=A,q=2'
    Out-VT ($esc + ']104;1' + $esc + '\' + $esc + '[0m' + $esc + '[?25h' + $esc + '[?1049l')
}

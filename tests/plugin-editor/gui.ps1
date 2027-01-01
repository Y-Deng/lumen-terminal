#requires -Version 7.2
param([Parameter(Mandatory)][string]$Runtime,[Parameter(Mandatory)][string]$Python,
    [Parameter(Mandatory)][string]$Sdk,[Parameter(Mandatory)][string]$Results,[switch]$ProcessView)
$ErrorActionPreference='Stop'
if (Test-Path -LiteralPath $Results) {throw 'Choose new output'}
$d=(New-Item -Type Directory -Path $Results).FullName
New-Item -Type Directory -Path "$d/temp"|Out-Null
$cli=(Get-Item -LiteralPath "$Runtime/bin/lumen.exe").FullName
$exe=(Get-Item -LiteralPath "$Runtime/Lumen-Rune.exe").FullName
$sdkTool=(Get-Item -LiteralPath "$Sdk/sdk/lumen_gui.py").FullName
$probeName='LUMEN_RUNE_GUI_PROBE'
. "$PSScriptRoot/isolated.ps1"
$before=(Get-FileHash -LiteralPath $exe).Hash
$src="$d/独立工程";$pkg="$d/labboard"
Invoke-LumenTestProgram $Python @('-I',$sdkTool,'init',$src) 'init'
$view=Get-Content -Raw -LiteralPath "$src/view.gui.json"|ConvertFrom-Json
$view.title='独立实验室 · 数据浏览'
$view|ConvertTo-Json -Depth 20|Set-Content -Encoding utf8NoBOM -LiteralPath "$src/view.gui.json"
Set-Content -LiteralPath "$src/unused.py" -Value 'raise AssertionError()'
Invoke-LumenTestProgram $Python @('-I',$sdkTool,'build',$src,$pkg) 'build'
if ((Get-ChildItem -LiteralPath $pkg -File).Count -ne 2 -or (Test-Path -LiteralPath "$pkg/unused.py")){throw 'Unexpected SDK file'}
if($ProcessView){
    $m=Get-Content -LiteralPath "$pkg/plugin.json" -Raw|ConvertFrom-Json
    $m.entry='main.py'
    $m|ConvertTo-Json|Set-Content -Encoding utf8NoBOM "$pkg/plugin.json"
    $script=@("import json","from pathlib import Path","from lumen import display",
        "display.gui(json.loads(Path(__file__).with_name('view.gui.json').read_bytes()))")
    $script | Set-Content -Encoding utf8NoBOM "$pkg/main.py"
}
Invoke-LumenTestProgram $cli @('plugin','install',$pkg) 'install'
Invoke-LumenTestProgram $exe @('--cwd',$d,'--test-session','--probe') 'gui'
if (Test-Path -LiteralPath "$d/failure.txt") {throw 'Check failure.txt'}
$res=Get-Content "$d/gui.json" -Raw|ConvertFrom-Json
if($res.title -cne $view.title -or $res.images -ne 1 -or $res.all -ne 4 -or $res.query -cne 'Muon' -or
    $res.matched -ne 1 -or $res.page -ne 1 -or !$res.reset -or $res.pane -ne $res.shell){throw 'Bad GUI result'}
foreach ($file in 'panel.png','filter.png','page.png') {
    if ((Get-Item -LiteralPath "$d/$file").Length -lt 1024) {throw "Missing capture $file"}
}
if((Get-Content -Raw "$d/plugin-state/last/labboard").Trim() -notmatch '^\d+ 0$'){throw 'Unexpected exit'}
Invoke-LumenTestProgram $cli @('plugin','remove','labboard') 'remove'
if((Get-FileHash -LiteralPath $exe).Hash -ne $before){throw 'Host changed'}
if(Get-ChildItem -LiteralPath "$d/temp" -Directory -Filter 'lumen-preview-*'){throw 'Media not released'}
$res|ConvertTo-Json

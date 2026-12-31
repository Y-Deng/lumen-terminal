#requires -Version 7.2
# Run in a dedicated pwsh process, never against the user's registry.
param([Parameter(Mandatory)][string]$Runtime, [Parameter(Mandatory)][string]$Results,
      [Parameter(Mandatory)][string]$Python)
$ErrorActionPreference='Stop'
$base=(New-Item -ItemType Directory -Path $Results).FullName
$source=(New-Item -ItemType Directory -Path "$base/local package 测试").FullName
$env:LUMEN_PLUGIN_STATE="$base/state"
$env:LUMEN_MEDIA_DIR=(New-Item -ItemType Directory -Path "$base/media").FullName
$env:LUMEN_EDITOR_SCOPE='fixture'
$env:LUMEN_PYTHON=(Resolve-Path -LiteralPath $Python).Path
$cli=(Get-Item -LiteralPath "$Runtime/bin/lumen.exe").FullName
$aliasHost=(Get-Item -LiteralPath "$Runtime/bin/lumen-plugin.exe").FullName
function Test-LumenPlugin([string[]]$Command,[int]$Code=0,[string]$Pattern='') {
    $text=(& $cli plugin @Command 2>&1 | Out-String)
    if($LASTEXITCODE -ne $Code -or $text -notmatch $Pattern) {throw "$Command ($LASTEXITCODE) $text"}
    "PASS $Command ($Code)"
}
function Write-LumenSample([string]$Version,[int]$Api=1) {
    @{id='counter';command='measure';name='fixture';version=$Version;api=$Api;entry='main.py'
      permissions=@('display');settings=@{units='m'};resources=@('number')}|
        ConvertTo-Json -Depth 5|Set-Content -LiteralPath "$source/plugin.json" -Encoding utf8NoBOM
    Set-Content -LiteralPath "$source/number" -Value $Version
}
@'
import json, os, sys, time
from pathlib import Path
data = Path(os.environ["LUMEN_PLUGIN_DATA"])
token = os.environ["LUMEN_PLUGIN_SESSION"]
grant = Path(os.environ["LUMEN_MEDIA_DIR"], "plugin-" + token + ".json")
assert json.loads(grant.read_text())["permissions"] == ["display"]
print(Path(__file__).with_name("number").read_text().strip(), json.loads(os.environ["LUMEN_PLUGIN_SETTINGS"])["units"])
if "wait" in sys.argv:
    (data / token).write_text("ready")
    for _ in range(500):
        if (data / "stop").exists():
            break
        time.sleep(.02)
    else:
        sys.exit(42)
if "crash" in sys.argv:
    os._exit(23)
'@ | Set-Content -LiteralPath "$source/main.py" -Encoding utf8NoBOM
Test-LumenPlugin @('doctor') 0 'yazi'
foreach($name in 'yazi','lcode'){
    Test-LumenPlugin @('disable',$name)
    & "$Runtime/bin/$name.exe" --version 2>&1|Out-Null
    if ($LASTEXITCODE -ne 1) {throw "$name bypassed disabled state"}
    Test-LumenPlugin @('enable',$name)
    Test-LumenPlugin @('remove',$name)
    Test-LumenPlugin @('run',$name,'--version') 1
    Test-LumenPlugin @('install',$name)
}
Write-LumenSample 1.0.0 99
Test-LumenPlugin @('install',$source) 1 'API'
Write-LumenSample 1.0.0
Test-LumenPlugin @('inspect',$source) 0 'counter'
Test-LumenPlugin @('install',$source)
Test-LumenPlugin @('run','measure') 0 '1.0.0 m'
Test-LumenPlugin @('config','counter','units','cm')
Write-LumenSample 2.0.0
Test-LumenPlugin @('update',$source)
Test-LumenPlugin @('run','measure') 0 '2.0.0 cm'
Test-LumenPlugin @('rollback','counter')
Test-LumenPlugin @('run','measure') 0 '1.0.0 cm'
Test-LumenPlugin @('run','measure','crash') 23
Test-LumenPlugin @('doctor') 0 'counter last exit 23'
$data="$base/state/data/counter"
$children=@()
try {
    foreach($i in 1,2) {
        $children+=Start-Process -FilePath $aliasHost -ArgumentList '--pane','counter','measure' -WindowStyle Hidden -PassThru -Wait
        if ($children[-1].ExitCode) { throw 'pane launcher failed' }
        $children+=Start-Process -FilePath $aliasHost -ArgumentList 'run','measure','wait' -WindowStyle Hidden -PassThru
    }
    $limit=(Get-Date).AddSeconds(8)
    while (@(Get-ChildItem -LiteralPath $data -File).Count -lt 2) {
        if ((Get-Date) -gt $limit) {throw 'instances not ready'}
        Start-Sleep -Milliseconds 25
    }
    Test-LumenPlugin @('remove','counter') 1
    if (@(Get-ChildItem -LiteralPath $env:LUMEN_MEDIA_DIR -File).Count -ne 2){throw 'grants not isolated'}
} finally {
    Set-Content -LiteralPath "$data/stop" -Value 'done'
    foreach($p in $children){if(!$p.WaitForExit(12000) -or $p.ExitCode){throw 'child failed'}}
}
if(Get-ChildItem -LiteralPath $env:LUMEN_MEDIA_DIR -File){throw 'grant leak'}
Test-LumenPlugin @('remove','counter')
Test-LumenPlugin @('run','measure') 1
if (!(Test-Path -LiteralPath "$data/stop")) {throw 'plugin data deleted'}
Test-LumenPlugin @('doctor')
'PASS two instances, process crash, grant cleanup and data retention'

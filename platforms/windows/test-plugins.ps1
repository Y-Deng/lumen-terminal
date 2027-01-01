#requires -Version 7.2
# Run in a dedicated pwsh process, never against the user's registry.
param([Parameter(Mandatory)][string]$Runtime, [Parameter(Mandatory)][string]$Results,
      [Parameter(Mandatory)][string]$Python, [switch]$CoreOnly)
$ErrorActionPreference='Stop'
$base=(New-Item -ItemType Directory -Path $Results).FullName
$source=(New-Item -ItemType Directory -Path "$base/local package 测试").FullName
$env:LUMEN_PLUGIN_STATE="$base/state"
$env:LUMEN_MEDIA_DIR=(New-Item -ItemType Directory -Path "$base/media").FullName
$env:LUMEN_EDITOR_SCOPE='fixture'
$env:LUMEN_PYTHON=(Resolve-Path -LiteralPath $Python).Path
$cli=(Get-Item -LiteralPath "$Runtime/bin/lumen.exe").FullName
$aliasHost=(Get-Item -LiteralPath "$Runtime/bin/lumen-plugin.exe").FullName
# Measure the installed executable set, including every public CLI alias.
# The sample is authored *after* freezing, outside the installation tree.
function Get-LumenHostSnapshot {
    $snapshot = [ordered]@{}
    $install = (Get-Item -LiteralPath $Runtime).FullName
    $paths = @((Get-Item -LiteralPath "$install/Lumen-Rune.exe")) +
        @(Get-ChildItem -LiteralPath "$install/bin","$install/sdk" -Recurse -File | Sort-Object FullName)
    foreach ($item in $paths) {
        $name = [IO.Path]::GetRelativePath($install,$item.FullName).Replace('\','/')
        $snapshot[$name] = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash
    }
    foreach($file in 'bin/lumen.exe','bin/lumen-preview.exe','bin/lumen-plugin.exe','sdk/lumen.py') {
        if(!$snapshot.Contains($file)){throw "Missing host file $file"}
    }
    return $snapshot
}
$expected = Get-LumenHostSnapshot
$expected | ConvertTo-Json | Set-Content -LiteralPath "$base/baseline.json"
function Assert-LumenUnchanged([string]$Stage) {
    $now = Get-LumenHostSnapshot
    $now | ConvertTo-Json | Set-Content -LiteralPath "$base/$Stage.json"
    if ($now.Count -ne $expected.Count) {throw "File set changed at $Stage"}
    foreach($name in $expected.Keys) {
        if ($now[$name] -cne $expected[$name]) {throw "Host changed at $Stage, $name"}
    }
    "PASS $Stage ($($now.Count) frozen file hashes)"
}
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
if "revoked" in sys.argv:
    assert not os.environ.get("LUMEN_PLUGIN_SESSION") and not os.environ.get("LUMEN_PLUGIN_PERMISSIONS")
    assert not list(Path(os.environ["LUMEN_MEDIA_DIR"]).glob("plugin-*.json"))
    print("grant absent")
    sys.exit(0)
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
if ($CoreOnly) {
    $entries = & $cli plugin list
    if ($LASTEXITCODE -or ($entries -join ' ' -match 'yazi|lcode')) { throw "Expected an installation without bundled tools" }
    $bundled = @()
} else {
    Test-LumenPlugin @('doctor') 0 'yazi'
    $bundled = @('yazi','lcode')
}
foreach($name in $bundled){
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
Assert-LumenUnchanged 'installed'
Test-LumenPlugin @('revoke','counter','display')
Test-LumenPlugin @('run','measure','revoked') 0 'grant absent'
Test-LumenPlugin @('grant','counter','editor.write') 1
Test-LumenPlugin @('grant','counter','display')
Test-LumenPlugin @('run','measure') 0 '1.0.0 m'
$oldMode=$env:LUMEN_GUI_ONLY
try {
    $env:LUMEN_GUI_ONLY='1'
    Test-LumenPlugin @('run','measure') 1 'LUMEN_GUI_ONLY'
} finally { $env:LUMEN_GUI_ONLY=$oldMode }
Assert-LumenUnchanged 'permissions'
Test-LumenPlugin @('disable','counter')
Test-LumenPlugin @('run','measure') 1
Test-LumenPlugin @('enable','counter')
Test-LumenPlugin @('config','counter','units','cm')
Write-LumenSample 2.0.0
Test-LumenPlugin @('update',$source)
Test-LumenPlugin @('run','measure') 0 '2.0.0 cm'
Assert-LumenUnchanged 'updated'
Write-LumenSample 3.0.0 99
Test-LumenPlugin @('update',$source) 1 'API'
Test-LumenPlugin @('run','measure') 0 '2.0.0 cm'
Assert-LumenUnchanged 'failed-update'
Test-LumenPlugin @('rollback','counter')
Test-LumenPlugin @('run','measure') 0 '1.0.0 cm'
Assert-LumenUnchanged 'rolled-back'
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
    Write-LumenSample 3.0.0
    Test-LumenPlugin @('update',$source) 1
    if (@(Get-ChildItem -LiteralPath $env:LUMEN_MEDIA_DIR -File).Count -ne 2){throw 'grants not isolated'}
} finally {
    Set-Content -LiteralPath "$data/stop" -Value 'done'
    foreach($p in $children){if(!$p.WaitForExit(12000) -or $p.ExitCode){throw 'child failed'}}
}
if(Get-ChildItem -LiteralPath $env:LUMEN_MEDIA_DIR -File){throw 'grant leak'}
Test-LumenPlugin @('remove','counter')
Test-LumenPlugin @('run','measure') 1
if (!(Test-Path -LiteralPath "$data/stop")) {throw 'plugin data deleted'}
if (Test-Path -LiteralPath "$base/state/packages/counter") {
    if (Get-ChildItem -LiteralPath "$base/state/packages/counter" -Force) {throw 'removed revisions still present'}
}
Assert-LumenUnchanged 'removed'
Test-LumenPlugin @('doctor')
'PASS two instances, process crash, grant cleanup and data retention'

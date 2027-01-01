#requires -Version 7.2
# Only manipulate our own isolated install. No user profile or global shortcuts.
param([Parameter(Mandatory)][string]$Setup,[Parameter(Mandatory)][string]$Results,[string]$PreviousSetup)
$ErrorActionPreference='Stop'
$installer=(Resolve-Path -LiteralPath $Setup).Path
$base=(New-Item -ItemType Directory -Path $Results).FullName
$dest=Join-Path $base 'Lumen 测试'
$cli=Join-Path $dest 'bin/lumen.exe'
$env:LUMEN_PLUGIN_STATE=Join-Path $base 'isolated-state'
function Invoke-LumenSetupTest([string]$Kind,[string]$Selected) {
    $flags=@('/ISOLATED=1','/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/NOICONS',"/DIR=""$dest""","/LOG=""$base\$Kind.log""","/COMPONENTS=""$Selected""")
    $p=Start-Process -FilePath $installer -ArgumentList $flags -WindowStyle Hidden -Wait -PassThru
    if($p.ExitCode){throw "Setup $Kind failed ($($p.ExitCode))"}
    foreach ($key in 'nvim','yazi','lcode') {
        $wanted=$key -eq "nvim" -or $key -in $Selected.Split(',')
        $entry=if($key -eq 'nvim'){"bin/nvim.exe"}else{"extensions/$key/plugin.json"}
        foreach ($rel in $entry,"components/$key.installed") {
            if ((Test-Path -LiteralPath "$dest/$rel") -ne $wanted) { throw "Wrong $Kind selection $rel" }
        }
    }
    & $cli doctor
    if ($LASTEXITCODE) {throw "Doctor failed on $Kind"}
    $list=(& $cli plugin doctor|Out-String)
    if($LASTEXITCODE){throw "Plugin doctor failed on $Kind"}
    foreach($name in 'yazi','lcode'){
        if(($list -match "(?m)^$name ") -ne ($name -in $Selected.Split(','))){throw "Wrong plugin registration $name on $Kind"}
    }
    "PASS $Kind"
}
Invoke-LumenSetupTest minimal 'core'
$sentinel=Join-Path $dest 'user-added.txt'
Set-Content -LiteralPath $sentinel -Value 'preserve'
Invoke-LumenSetupTest add 'core,yazi'
Remove-Item -LiteralPath "$dest/extensions/yazi/bin/adapter.exe"
& $cli doctor
if (!$LASTEXITCODE) {throw 'Doctor missed a deleted file'}
Invoke-LumenSetupTest repair 'core,yazi'
$config=Join-Path $dest 'extensions/yazi/integrations/yazi/yazi.toml'
Set-Content -LiteralPath $config -Value '# customized'
Invoke-LumenSetupTest remove 'core'
if((Get-Content -LiteralPath $config) -ne '# customized'){throw 'Custom template was unexpectedly removed'}
'PASS deselection kept a modified template'
Remove-Item -LiteralPath $config
if (Test-Path -LiteralPath "$dest/extensions/yazi/yazi/yazi.exe") {throw 'Component data remains'}
Invoke-LumenSetupTest full 'core,nvim,yazi,lcode'
if ((Get-Content -LiteralPath $sentinel) -ne 'preserve') {throw 'Unexpected data change'}
$manifest=Get-Content -Raw -LiteralPath "$dest/manifest.json"|ConvertFrom-Json -AsHashtable
foreach($file in $manifest.files.GetEnumerator()){
    if((Get-FileHash -LiteralPath (Join-Path $dest $file.Key)).Hash -ne $file.Value){throw "Hash mismatch $($file.Key)"}
}
"PASS $($manifest.files.Count) files matched"
& $cli component list
if ($LASTEXITCODE){throw 'Component listing failed'}
# Change an installed file after Setup exits. Its digest must be checked
# at uninstall time, including after repeated add and repair operations.
Set-Content -LiteralPath $config -Value '# customized after install'
$uninstaller=(Get-Item -LiteralPath "$dest/unins000.exe").FullName
$p=Start-Process -FilePath $uninstaller -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',"/LOG=""$base\uninstall.log""") -WindowStyle Hidden -Wait -PassThru
if($p.ExitCode -or (Test-Path -LiteralPath "$dest/Lumen-Rune.exe") -or (Get-Content -LiteralPath $sentinel) -ne 'preserve'){throw 'Uninstall failed'}
if((Get-Content -LiteralPath $config) -ne '# customized after install'){throw 'Uninstall removed modified template'}
$unexpected=Get-ChildItem -LiteralPath $dest -File -Force -Recurse | Where-Object FullName -notin @($sentinel,$config)
if($unexpected){throw "Managed files left behind, first: $(@($unexpected)[0].FullName)"}
foreach($dir in (Get-ChildItem -LiteralPath $dest -Directory -Recurse -Force)){
    if(!$config.StartsWith(($dir.FullName + '\'),[StringComparison]::OrdinalIgnoreCase)){
        throw "Unexpected leftover directory $($dir.FullName)"
    }
}
'PASS uninstall kept only the local file, modified template and necessary parent directories'

if($PreviousSetup){
    $previous=(Resolve-Path -LiteralPath $PreviousSetup).Path
    if ((Get-FileHash -LiteralPath $previous).Hash -ne 'be3bcd613086b8b2904e8550b1a231cabee840e97b9dcaddab4453377e7d5d0c'){
        throw 'Expected original alpha.16 x64 installer'
    }
    $dest=Join-Path $base 'Upgrade'
    $cli=Join-Path $dest 'bin/lumen.exe'
    $flags=@('/ISOLATED=1','/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/NOICONS',"/DIR=""$dest""","/LOG=""$base\previous.log""",'/TYPE=full')
    $p=Start-Process -FilePath $previous -ArgumentList $flags -WindowStyle Hidden -Wait -PassThru
    if ($p.ExitCode -or !(Test-Path -LiteralPath "$dest/opencode/opencode.exe")) {throw 'Previous installer failed'}
    $old=Join-Path $dest 'yazi/ya.exe'
    $custom=Join-Path $dest 'yazi/local.txt'
    Set-Content -LiteralPath $custom -Value 'custom'
    [IO.File]::AppendAllText($old,'modified fixture')
    $hash=(Get-FileHash -LiteralPath $old).Hash
    Invoke-LumenSetupTest upgrade-core 'core'
    Invoke-LumenSetupTest upgrade 'core,yazi,lcode'
    if((Get-FileHash -LiteralPath $old).Hash -ne $hash -or
        (Get-Content -LiteralPath $custom) -ne 'custom' -or
        (Test-Path -LiteralPath "$dest/yazi/yazi.exe") -or
        (Test-Path -LiteralPath "$dest/opencode/opencode.exe")){throw 'Unsafe or incomplete upgrade'}
    "PASS alpha.16 upgrade kept changed binary and additional file"
    $p=Start-Process -FilePath "$dest/unins000.exe" -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',"/LOG=""$base\remove-upgrade.log""") -WindowStyle Hidden -Wait -PassThru
    if ($p.ExitCode -or (Test-Path -LiteralPath "$dest/Lumen-Rune.exe") -or
        (Get-Content -LiteralPath $custom) -ne 'custom'){throw 'Upgrade uninstall failed'}
    if(Test-Path -LiteralPath "$dest/extensions"){throw 'Unexpected plugin directories after upgrade uninstall'}
    'PASS upgrade uninstall kept additional file without plugin directory debris'
}

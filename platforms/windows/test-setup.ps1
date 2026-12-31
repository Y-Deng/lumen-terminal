#requires -Version 7.2
# Only manipulate our own isolated install. No user profile or global shortcuts.
param([Parameter(Mandatory)][string]$Setup,[Parameter(Mandatory)][string]$Results)
$ErrorActionPreference='Stop'
$installer=(Resolve-Path -LiteralPath $Setup).Path
$base=(New-Item -ItemType Directory -Path $Results).FullName
$dest=Join-Path $base 'Lumen 测试'
$cli=Join-Path $dest 'bin/lumen.exe'
function Invoke-LumenSetupTest([string]$Kind,[string]$Selected) {
    $flags=@('/ISOLATED=1','/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/NOICONS',"/DIR=""$dest""","/LOG=""$base\$Kind.log""","/COMPONENTS=""$Selected""")
    $p=Start-Process -FilePath $installer -ArgumentList $flags -WindowStyle Hidden -Wait -PassThru
    if($p.ExitCode){throw "Setup $Kind failed ($($p.ExitCode))"}
    foreach ($key in 'nvim','yazi','lcode') {
        $wanted=$key -in $Selected.Split(',')
        foreach ($rel in "bin/$key.exe","components/$key.installed") {
            if ((Test-Path -LiteralPath "$dest/$rel") -ne $wanted) { throw "Wrong $Kind selection $rel" }
        }
    }
    & $cli doctor
    if ($LASTEXITCODE) {throw "Doctor failed on $Kind"}
    "PASS $Kind"
}
Invoke-LumenSetupTest minimal 'core'
$sentinel=Join-Path $dest 'user-added.txt'
Set-Content -LiteralPath $sentinel -Value 'preserve'
Invoke-LumenSetupTest add 'core,yazi'
Remove-Item -LiteralPath "$dest/bin/yazi.exe"
& $cli doctor
if (!$LASTEXITCODE) {throw 'Doctor missed a deleted file'}
Invoke-LumenSetupTest repair 'core,yazi'
Invoke-LumenSetupTest remove 'core'
if (Test-Path -LiteralPath "$dest/yazi/yazi.exe") {throw 'Component data remains'}
Invoke-LumenSetupTest full 'core,nvim,yazi,lcode'
if ((Get-Content -LiteralPath $sentinel) -ne 'preserve') {throw 'Unexpected data change'}
$manifest=Get-Content -Raw -LiteralPath "$dest/manifest.json"|ConvertFrom-Json -AsHashtable
foreach($file in $manifest.files.GetEnumerator()){
    if((Get-FileHash -LiteralPath (Join-Path $dest $file.Key)).Hash -ne $file.Value){throw "Hash mismatch $($file.Key)"}
}
"PASS $($manifest.files.Count) files matched"
& $cli component list
if ($LASTEXITCODE){throw 'Component listing failed'}
$uninstaller=(Get-Item -LiteralPath "$dest/unins000.exe").FullName
$p=Start-Process -FilePath $uninstaller -ArgumentList @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART',"/LOG=""$base\uninstall.log""") -WindowStyle Hidden -Wait -PassThru
if($p.ExitCode -or (Test-Path -LiteralPath "$dest/Lumen-Rune.exe") -or (Get-Content -LiteralPath $sentinel) -ne 'preserve'){throw 'Uninstall failed'}
if(Get-ChildItem -LiteralPath $dest -File -Recurse | Where-Object FullName -ne $sentinel){throw 'Managed files left behind'}
'PASS uninstall preserved the local file'

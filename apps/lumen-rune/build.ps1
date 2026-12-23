#requires -Version 7.2
param([switch]$Offline, [string]$Toolchain='1.99.1')
$ErrorActionPreference='Stop'
$options=@()
if ($Offline) { $options+='--offline' }
node "$PSScriptRoot/prepare.mjs" @options
if ($LASTEXITCODE) { throw 'Rune dependency preparation failed' }
$flags=@('--release','--locked','--manifest-path',"$PSScriptRoot/Cargo.toml")
if ($Offline) { $flags+='--offline' }
foreach ($step in 'test','build') {
    cargo "+$Toolchain" $step @flags
    if ($LASTEXITCODE) { throw "cargo $step failed" }
}

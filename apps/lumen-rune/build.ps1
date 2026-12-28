#requires -Version 7.2
param([switch]$Offline, [string]$Toolchain='1.99.1')
$ErrorActionPreference='Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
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
# Keep the fallback renderer on the same TeX implementation as the vector worker.
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }
$media = @('--release','--locked','--manifest-path',"$repo/Cargo.toml",'-p','lumen-media','-p','lumen-platform','--bins','--target-dir',$target)
if ($Offline) { $media+='--offline' }
cargo "+$Toolchain" build @media
if ($LASTEXITCODE) { throw 'Shared media and launcher build failed' }

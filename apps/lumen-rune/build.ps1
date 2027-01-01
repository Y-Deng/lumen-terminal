#requires -Version 7.2
param([switch]$Offline, [string]$Toolchain='1.99.1')
$ErrorActionPreference='Stop'
$repo = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$options=@()
if ($Offline) { $options+='--offline' }
node "$PSScriptRoot/prepare.mjs" @options
if ($LASTEXITCODE) { throw 'Rune dependency preparation failed' }
$manifest = if ($env:LUMEN_RUNE_SHARED_INPUT) { "$repo/runtime/rune-build/Cargo.toml" } else { "$PSScriptRoot/Cargo.toml" }
$flags=@('--release','--locked','--manifest-path',$manifest)
if ($Offline) { $flags+='--offline' }
foreach ($step in 'test','build') {
    cargo "+$Toolchain" $step @flags
    if ($LASTEXITCODE) { throw "cargo $step failed" }
}
# The Rune worker now also serves the three media command names.
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }
$media = @('--release','--locked','--manifest-path',"$repo/Cargo.toml",'-p','lumen-tools','-p','lumen-launchers','--no-default-features','--bins','--target-dir',$target)
if ($Offline) { $media+='--offline' }
cargo "+$Toolchain" build @media
if ($LASTEXITCODE) { throw 'Platform launcher build failed' }

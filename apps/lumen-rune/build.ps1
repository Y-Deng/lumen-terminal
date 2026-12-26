#requires -Version 7.2
param([switch]$Offline, [string]$Toolchain='1.99.1')
$ErrorActionPreference='Stop'
if (!$IsWindows) { throw 'This prototype was developed for Windows.' }
$repo=(Resolve-Path "$PSScriptRoot/../..").Path
$src=Join-Path (Split-Path -Parent $repo) 'lumen-rune-src-521264d'
$rev='521264d37095fc50112d955e08dfcfebd3f56433'
function Invoke-CheckedGit {
    git -C $src -c core.longpaths=true @args
    if ($LASTEXITCODE) { throw "Git failed in $src" }
}
if (!(Test-Path -LiteralPath $src)) {
    if ($Offline) { throw "Missing Rune source $src" }
    New-Item -ItemType Directory -Path $src | Out-Null
    Invoke-CheckedGit init -q
    Invoke-CheckedGit -c http.version=HTTP/1.1 fetch --no-tags --depth=1 https://github.com/anomalyco/rune.git $rev
    Invoke-CheckedGit checkout --detach $rev
}
if (!(Test-Path -LiteralPath "$src/.git") -or (Invoke-CheckedGit rev-parse HEAD) -ne $rev -or (Invoke-CheckedGit status --porcelain)) {
    throw "Expected clean sibling checkout at $rev in $src. Existing files were not replaced."
}
# Build from a private export so earlier Rune exports and the upstream tree stay untouched.
$patched="$src-input"
$file='crates/rune-window/src/win32/pointer.rs'
$patch=Join-Path $PSScriptRoot 'win32-wheel.patch'
$imePatch=Join-Path $PSScriptRoot 'win32-ime.patch'
$imeFile=Join-Path $PSScriptRoot 'src/win32_ime.rs'
$imeExport=Join-Path $patched 'crates/rune-window/src/win32/lumen_ime.rs'
if (!(Test-Path -LiteralPath $patched)) {
    $prefix=$patched.Replace('\','/')+'/'
    Invoke-CheckedGit -c core.autocrlf=false checkout-index --all "--prefix=$prefix"
    git -C $patched apply --unidiff-zero --whitespace=error $patch
    if ($LASTEXITCODE) { throw 'Cannot apply Rune wheel patch' }
    git -C $patched apply --unidiff-zero --whitespace=error $imePatch
    if ($LASTEXITCODE) { throw 'Cannot apply Rune IME patch' }
    Copy-Item -LiteralPath $imeFile -Destination $imeExport
}
if ((git hash-object -- "$patched/$file") -ne '8b99560ac4783ce9d81909b6cb0fa4b903fcdf98') {
    throw "Unexpected wheel source in $patched. Use a clean build directory."
}
git -C $patched apply --reverse --check --unidiff-zero $patch
if ($LASTEXITCODE) { throw "Wheel patch does not match $patched" }
git -C $patched apply --reverse --check --unidiff-zero $imePatch
if ($LASTEXITCODE -or (Get-FileHash $imeFile).Hash -ne (Get-FileHash $imeExport).Hash) {
    throw "IME sources do not match $patched. Use a clean build directory."
}
$flags=@('--release','--locked','--manifest-path',"$PSScriptRoot/Cargo.toml")
if ($Offline) { $flags+='--offline' }
foreach ($step in 'test','build') {
    cargo "+$Toolchain" $step @flags
    if ($LASTEXITCODE) { throw "cargo $step failed" }
}
# Keep the fallback renderer on the same TeX implementation as the vector worker.
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }
$media = @('--release','--locked','--manifest-path',"$repo/Cargo.toml",'-p','lumen-media','--bin','lumen-media','--target-dir',$target)
if ($Offline) { $media+='--offline' }
cargo "+$Toolchain" build @media
if ($LASTEXITCODE) { throw 'lumen-media build failed' }

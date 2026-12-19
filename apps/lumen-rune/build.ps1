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
$flags=@('--release','--locked','--manifest-path',"$PSScriptRoot/Cargo.toml")
if ($Offline) { $flags+='--offline' }
foreach ($step in 'test','build') {
    cargo "+$Toolchain" $step @flags
    if ($LASTEXITCODE) { throw "cargo $step failed" }
}

param(
    [Parameter(Mandatory=$true)][string]$ProfilePath,
    [Parameter(Mandatory=$true)][string]$BackupDirectory
)
$ErrorActionPreference = 'Stop'
$profileFile = [System.IO.Path]::GetFullPath($ProfilePath)
$backup = [System.IO.Path]::GetFullPath($BackupDirectory)
$source = Join-Path $PSScriptRoot '../integrations/shell/yazi.ps1'
$begin = '# BEGIN LUMEN-YAZI-CWD'
$end = '# END LUMEN-YAZI-CWD'
$block = "`r`n$begin`r`n" + ([System.IO.File]::ReadAllText($source).TrimEnd() -replace "`r?`n", "`r`n") + "`r`n$end`r`n"
$existed = [System.IO.File]::Exists($profileFile)
$bytes = if ($existed) { [System.IO.File]::ReadAllBytes($profileFile) } else { [byte[]]@() }
# Preserve the existing byte prefix and its encoding. Our appended block is ASCII.
$encoding = [System.Text.UTF8Encoding]::new($false)
if ($bytes.Length -ge 2 -and $bytes[0] -eq 255 -and $bytes[1] -eq 254) { $encoding = [System.Text.Encoding]::Unicode }
elseif ($bytes.Length -ge 2 -and $bytes[0] -eq 254 -and $bytes[1] -eq 255) { $encoding = [System.Text.Encoding]::BigEndianUnicode }
$existing = $encoding.GetString($bytes)
if ($existing.Contains($begin)) {
    if (-not $existing.EndsWith($block)) { throw 'Existing Lumen Yazi block differs; preserve it and review before updating.' }
    [pscustomobject]@{profile=$profileFile;changed=$false;reason='Identical block already installed'} | ConvertTo-Json
    exit 0
}
# Refuse to overwrite a previous backup.
if (Test-Path -LiteralPath $backup) { throw "Backup directory already exists: $backup" }
[System.IO.Directory]::CreateDirectory($backup) | Out-Null
if ($existed) { [System.IO.File]::WriteAllBytes((Join-Path $backup 'original-profile.ps1'), $bytes) }
$combined = [byte[]]($bytes + $encoding.GetBytes($block))
$tokens = $null; $parseErrors = $null
[System.Management.Automation.Language.Parser]::ParseInput($encoding.GetString($combined), [ref]$tokens, [ref]$parseErrors) | Out-Null
if ($parseErrors.Count) { throw 'Profile syntax validation failed; original profile was not changed.' }
[System.IO.Directory]::CreateDirectory([System.IO.Path]::GetDirectoryName($profileFile)) | Out-Null
# Recheck just before writing so edits made during preparation are not replaced.
$current = if ([System.IO.File]::Exists($profileFile)) { [System.IO.File]::ReadAllBytes($profileFile) } else { [byte[]]@() }
if ([Convert]::ToBase64String($current) -ne [Convert]::ToBase64String($bytes)) { throw 'Profile changed during installation; retry after reviewing it.' }
[System.IO.File]::WriteAllBytes($profileFile, $combined)
$result = [pscustomobject]@{profile=$profileFile;changed=$true;existedBefore=$existed;backup=$backup;scope='Only TERM_PROGRAM=LumenIced; q follows cwd, Q keeps original cwd'}
$result | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $backup 'installation.json') -Encoding UTF8
$result | ConvertTo-Json

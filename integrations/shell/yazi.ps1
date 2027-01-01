# Only Lumen panes override the command; ordinary PowerShell is unchanged.
if ($env:TERM_PROGRAM -in @('Lumen','LumenIced') -and $env:LUMEN_HOME) {
    function global:yazi {
        $launcher = Join-Path $env:LUMEN_HOME 'bin/yazi.exe'
        if (-not (Test-Path -LiteralPath $launcher -PathType Leaf)) {
            throw "Bundled Yazi launcher not found: $launcher"
        }
        $cwdFile = [System.IO.Path]::GetTempFileName()
        $exitCode = 1
        try {
            & $launcher @args "--cwd-file=$cwdFile"
            $exitCode = $LASTEXITCODE
            # q writes cwd; Q (--no-cwd-file) leaves our unique file empty.
            if ($exitCode -eq 0 -and (Test-Path -LiteralPath $cwdFile -PathType Leaf)) {
                $directory = [System.IO.File]::ReadAllText($cwdFile, [System.Text.Encoding]::UTF8)
                $directory = $directory.TrimEnd([char[]]"`r`n")
                if ($directory -and (Test-Path -LiteralPath $directory -PathType Container)) {
                    Set-Location -LiteralPath $directory
                }
            }
        }
        finally {
            Remove-Item -LiteralPath $cwdFile -Force -ErrorAction SilentlyContinue
            $global:LASTEXITCODE = $exitCode
        }
    }
}

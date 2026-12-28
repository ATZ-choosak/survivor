# Runs every check a change must pass. Stops at the first failure.
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $steps = @(
        , @('fmt', '--all', '--check')
        , @('clippy', '--workspace', '--all-targets', '--all-features', '--', '-D', 'warnings')
        , @('test', '--workspace')
    )
    foreach ($step in $steps) {
        Write-Host "==> cargo $($step -join ' ')"
        & cargo @step
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    Write-Host 'All checks passed.'
}
finally {
    Pop-Location
}

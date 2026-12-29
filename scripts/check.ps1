# Runs every check a change must pass. Stops at the first failure.
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $steps = @(
        , @('fmt', '--all', '--check')
        , @('clippy', '--workspace', '--all-targets', '--all-features', '--', '-D', 'warnings')
        , @('test', '--workspace', '--no-run')
    )
    foreach ($step in $steps) {
        Write-Host "==> cargo $($step -join ' ')"
        & cargo @step
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    # Everything is built, so the crates can be tested at the same time. Their output is kept
    # apart and shown when all are done.
    Write-Host '==> cargo test, every crate at once'
    $results = 'game', 'sim', 'worldgen' | ForEach-Object -Parallel {
        $output = & cargo test -p $_ 2>&1 | Out-String
        [pscustomobject]@{ Crate = $_; Code = $LASTEXITCODE; Output = $output }
    }
    foreach ($result in $results) { Write-Host $result.Output }
    $failed = @($results | Where-Object Code -ne 0)
    if ($failed) {
        Write-Host "Tests failed in: $($failed.Crate -join ', ')"
        exit 1
    }
    Write-Host 'All checks passed.'
}
finally {
    Pop-Location
}

# Runs every check a change must pass. Stops at the first failure.
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $steps = @(
        , @('fmt', '--all', '--check')
        , @('clippy', '--workspace', '--all-targets', '--all-features', '--', '-D', 'warnings')
        , @('test', '--workspace', '--doc')
    )
    foreach ($step in $steps) {
        Write-Host "==> cargo $($step -join ' ')"
        & cargo @step
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    Write-Host '==> cargo test --workspace --no-run'
    $messages = & cargo test --workspace --no-run --message-format=json-render-diagnostics
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    $tests = @($messages | ConvertFrom-Json |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.profile.test -and $_.executable })
    if (-not $tests) { throw 'cargo built no tests' }
    # Run the built files themselves, a few at a time. `cargo test -p` would build them again,
    # because one crate alone gets other dependency features than the workspace. Like under
    # cargo, each runs in the folder of its crate. Output is shown when all are done.
    Write-Host "==> $($tests.Count) test programs, three at a time"
    $results = $tests | ForEach-Object -ThrottleLimit 3 -Parallel {
        $crate = Split-Path $_.manifest_path -Parent
        Set-Location $crate
        $clock = [Diagnostics.Stopwatch]::StartNew()
        $output = & $_.executable 2>&1 | Out-String
        [pscustomobject]@{
            Name = "$(Split-Path $crate -Leaf)/$($_.target.name)"
            Code = $LASTEXITCODE
            Output = $output
            Seconds = [int]$clock.Elapsed.TotalSeconds
        }
    }
    foreach ($result in $results) {
        Write-Host "--- $($result.Name), $($result.Seconds) s"
        Write-Host $result.Output
    }
    $failed = @($results | Where-Object Code -ne 0)
    if ($failed) {
        Write-Host "Tests failed in: $($failed.Name -join ', ')"
        exit 1
    }
    Write-Host 'All checks passed.'
}
finally {
    Pop-Location
}

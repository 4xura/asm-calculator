param([switch]$Test)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    & cargo build --locked --release
    if ($LASTEXITCODE) { throw 'Native build failed.' }
    $binary = Join-Path $target 'release\AsmCalculator.exe'
    if ($Test) {
        & cargo test --locked --release
        if ($LASTEXITCODE) { throw 'Application tests failed.' }
        & '.\tests\desktop.ps1' -Executable $binary
    }
    New-Item -ItemType Directory -Path 'bin' -Force | Out-Null
    Copy-Item -LiteralPath $binary -Destination 'bin\AsmCalculator.exe' -Force
    Write-Output "Ready in $PSScriptRoot\bin\AsmCalculator.exe"
} finally {
    Pop-Location
}

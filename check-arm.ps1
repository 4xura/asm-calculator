# Optional emulated register arithmetic comparison.
# The reference generator requires unicorn==2.1.4 and keystone-engine==0.9.2.
param([string]$Python = 'python')

$ErrorActionPreference = 'Stop'
$previous = $env:ASM_ARM_VECTORS
Push-Location -LiteralPath $PSScriptRoot
try {
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    $folder = New-Item -ItemType Directory -Force -Path $target
    $vectors = Join-Path $folder.FullName 'arm-reference.tsv'
    & $Python -B '.\tests\arm\reference.py' $vectors
    if ($LASTEXITCODE) { throw 'ARM reference generation failed.' }

    $env:ASM_ARM_VECTORS = $vectors
    & cargo test --release --locked --test arm_oracle -- --ignored --nocapture
    if ($LASTEXITCODE) { throw 'ARM reference comparison failed.' }
} finally {
    $env:ASM_ARM_VECTORS = $previous
    Pop-Location
}

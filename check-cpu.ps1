# Optional comparison against native Intel/AMD instructions on Windows x64.
# Toolchain: Rust MSVC, Visual Studio C++ tools for x86/x64, Windows SDK.
$ErrorActionPreference = 'Stop'
$vswhere = Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Microsoft Visual Studio\Installer\vswhere.exe'
if (-not (Test-Path -LiteralPath $vswhere)) { throw 'Install Visual Studio C++ tools for x86 and x64.' }
$install = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $install) { throw 'Install Visual Studio C++ tools for x86 and x64.' }
$folder = Join-Path $PSScriptRoot 'target\x86-cpu'
New-Item -ItemType Directory -Path $folder -Force | Out-Null
Push-Location -LiteralPath $folder
try {
    & "$PSScriptRoot\tests\hardware\build.cmd" $install
    if ($LASTEXITCODE) { throw 'CPU reference build failed.' }
    Set-Location -LiteralPath $PSScriptRoot
    & cargo test --release --locked --test x86_cpu --target x86_64-pc-windows-msvc -- --ignored --nocapture
    if ($LASTEXITCODE) { throw 'One or more CPU comparisons failed.' }
} finally {
    Pop-Location
}

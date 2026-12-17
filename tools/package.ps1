# Build both release archives from the same tested executable.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem

function Write-ReleaseArchive {
    param([string]$Path, [string[]]$Files, [switch]$Portable)
    $buffer = [IO.MemoryStream]::new()
    try {
        $zip = [IO.Compression.ZipArchive]::new($buffer, [IO.Compression.ZipArchiveMode]::Create, $true)
        try {
            foreach ($relative in $Files) {
                $entry = if ($Portable) { 'AsmCalculator.exe' } else { 'asm-calculator/' + $relative.Replace('\','/') }
                $source = Join-Path $root $relative
                [IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                    $zip, $source, $entry, [IO.Compression.CompressionLevel]::Optimal
                ) | Out-Null
            }
        } finally { $zip.Dispose() }
        [IO.File]::WriteAllBytes($Path, $buffer.ToArray())
    } finally { $buffer.Dispose() }
}

$root = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $root
try {
    & .\build.ps1 -Test
    $metadata = & cargo metadata --locked --no-deps --format-version 1
    if ($LASTEXITCODE) { throw 'Cannot read Cargo project metadata.' }
    $version = ($metadata | ConvertFrom-Json).packages[0].version
    $exe = Get-Item -LiteralPath 'bin\AsmCalculator.exe'
    if ($version -ne $exe.VersionInfo.ProductVersion -or $version -ne $exe.VersionInfo.FileVersion) {
        throw 'Align the version in Cargo.toml and assets/app.rc before packaging.'
    }
    $image = [IO.File]::ReadAllBytes($exe.FullName)
    if ([BitConverter]::ToUInt16($image, [BitConverter]::ToInt32($image, 60) + 4) -ne 0x8664) {
        throw 'Use the x86_64-pc-windows-msvc target for the Windows x64 release.'
    }

    # Include Cargo's hidden build configuration. Exclude target, local settings,
    # development environments, test output and earlier archives.
    $files = @(
        '.cargo\config.toml', '.gitattributes', '.gitignore', 'Cargo.toml', 'Cargo.lock', 'build.rs',
        'build.ps1', 'check-arm.ps1', 'check-cpu.ps1', 'tools\package.ps1',
        'README.md', 'VALIDATION.md', 'bin\AsmCalculator.exe',
        'assets\Calculator.ico', 'assets\app.manifest', 'assets\app.rc',
        'tests\desktop.ps1', 'tests\arm\reference.py', 'tests\hardware\build.cmd',
        'tests\hardware\Decimal.cpp', 'tests\hardware\Reference.asm'
    )
    foreach ($pattern in 'src\*.rs','tests\*.rs','docs\*.md','docs\images\*.png') {
        $files += Get-ChildItem -Path $pattern -File | ForEach-Object { $_.FullName.Substring($root.Length + 1) }
    }
    $dist = (New-Item -ItemType Directory -Path 'dist' -Force).FullName
    $portable = Join-Path $dist "asm-calculator-$version-windows-x64.zip"
    $project = Join-Path $dist "asm-calculator-$version-project.zip"
    Write-ReleaseArchive -Path $portable -Files 'bin\AsmCalculator.exe' -Portable
    Write-ReleaseArchive -Path $project -Files ($files | Sort-Object -Unique)
    $sums = foreach ($file in $exe.FullName,$portable,$project) {
        $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $([IO.Path]::GetFileName($file))"
    }
    $sums | Set-Content -LiteralPath (Join-Path $dist 'SHA256SUMS.txt') -Encoding ASCII
    Write-Output "ASM Calculator $version release files are in $dist."
} finally { Pop-Location }

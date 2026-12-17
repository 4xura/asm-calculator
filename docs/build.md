# Build ASM Calculator

[Quick start](../README.md) · [x86 reference](reference.md) · [ARM reference](arm.md) · [Validation](../VALIDATION.md)

## Requirements

The native x64 application runs on Windows 10 (version 1607 or later) or Windows 11. The minimum version follows the [Windows DPI API requirements](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-adjustwindowrectexfordpi). The release uses the [Universal C Runtime included with Windows](https://learn.microsoft.com/en-us/cpp/c-runtime-library/crt-library-features?view=msvc-170) and links the Visual C++ support routines statically. No separate runtime installation or application DLLs are required.

To build from source, install these tools on an x64 Windows computer.

- Rust and Cargo with the stable `x86_64-pc-windows-msvc` toolchain
- Visual Studio or Build Tools with the **Desktop development with C++** workload, including the x86 and x64 MSVC tools and a Windows SDK
- PowerShell for the build and comparison scripts

## Build the executable

Open PowerShell in the directory containing `Cargo.toml` and run the build script.

```powershell
.\build.ps1
```

The script copies the release executable to `bin\AsmCalculator.exe`. This single file supports both x86 and ARM calculations.

To build directly with Cargo, keep the supplied `Cargo.lock` and run the following command from the same directory.

```powershell
cargo build --release --locked
```

Cargo writes the executable to `target\release\AsmCalculator.exe` by default. The build uses the Windows SDK resource compiler for the icon and application manifest. If the SDK is in a custom directory, set the `RC` environment variable to the full path of `rc.exe` before building.

The release uses Rust’s `core` and `alloc` libraries with the standard Windows process startup routine. Build with the checked-in Cargo configuration and lockfile to preserve the release linkage and resource settings.

## Run the test suite

```powershell
.\build.ps1 -Test
```

The build script runs Cargo tests, then starts a temporary instance of the release executable for the Win32 control checks in `tests/desktop.ps1`. It closes that instance when the checks finish. To run the Rust tests alone, use `cargo test --release --locked`.

The standard suite covers x86 and ARM arithmetic, status flags and branch conditions, 32-bit and 64-bit values, byte order and number conversion. Floating-point tests compare both the parsed bit patterns and the displayed text with the previous Rust implementation. The desktop suite checks rounding in the release executable. The native CPU and emulator comparisons below run separately.

## Package a release

Run the packaging script from the project root.

```powershell
.\tools\package.ps1
```

The script builds and tests the executable, checks its version against `Cargo.toml`, and writes three files to `dist\`.

| File | Contents |
| --- | --- |
| `asm-calculator-<version>-windows-x64.zip` | The standalone `AsmCalculator.exe` |
| `asm-calculator-<version>-project.zip` | Source, build scripts, tests, documentation and the executable in `bin\` |
| `SHA256SUMS.txt` | SHA-256 checksums of both archives and the executable |

The full project archive includes the Cargo lockfile and build configuration. Cargo downloads the listed dependencies on the first build if they are absent from the local cache.

## Compare x86 results with the CPU

This optional check requires an x64 processor with POPCNT, BMI1 and LZCNT support.

```powershell
.\check-cpu.ps1
```

The script builds the reference helpers in `target\x86-cpu\`. The test compares integer results, defined and preserved flags, and conditional jumps with processor output. A separate 32-bit process evaluates DAA and DAS. These helpers are only used by the test suite.

## Compare ARM results with an emulator

The optional ARM check uses Python 3, Unicorn 2.1.4 and Keystone Engine 0.9.2. The following commands create an isolated Python environment beside the project directory.

```powershell
python -m venv ..\asm-arm-env
$python = '..\asm-arm-env\Scripts\python.exe'
& $python -m pip install unicorn==2.1.4 keystone-engine==0.9.2
.\check-arm.ps1 -Python $python
```

The script compares arithmetic results, flags and conditions with emulated Cortex-A15 and Cortex-A57 processors. It covers A32 and both register widths of A64. Each instruction runs with all 16 input combinations of N, Z, C and V.

See the [validation report](../VALIDATION.md) for coverage and limitations.

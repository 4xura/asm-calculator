# ASM Calculator 1.1.0 validation

[Quick start](README.md) · [ARM reference](docs/arm.md) · [Build and test](docs/build.md)

The native Rust executable for Windows x64 passed the following checks. The x86 reference ran on an Intel Core Ultra 9 275HX. The ARM reference ran in Unicorn 2.1.4 with Cortex-A15 and Cortex-A57 CPU models.

| Instruction set | Operands | Instructions | Result and flag comparisons | Mismatches |
| --- | --- | ---: | ---: | ---: |
| x86 | 32-bit | 44 | 416,638 | 0 |
| x86 | 64-bit | 44 | 434,338 | 0 |
| ARM A32 | 32-bit R | 44 | 83,720 | 0 |
| ARM A64 | 32-bit W | 44 | 90,102 | 0 |
| ARM A64 | 64-bit X | 44 | 96,758 | 0 |

## ARM

Across **270,580 instruction cases**, the calculator matched the emulated register results and N, Z, C and V flags. Each instruction ran with all 16 combinations of incoming flags. A separate mask checks which flags the operation updates and which it preserves, including cases that write the same flag value as the input.

The comparison includes shift counts from 0 through 255, carry and borrow inputs, division with traps disabled, signed limits, zero-extension of W results, and the conditional select family. For CMP, CMN, TST and TEQ, the reference records the flags first and runs a separate non-flag-setting operation to check the temporary value.

All **672 branch-condition checks** passed across the three register modes, 14 conditions and 16 incoming flag states. The reference uses conditional moves in A32 and CSET in A64. The independent arithmetic tests also check the flags against full-precision integer calculations.

## x86

The two widths share 42 operations. DAA and DAS are checked in a separate x86 process and CDQE and CQO in x64. The CPU helper captures register results, the six arithmetic flags and conditional outcomes. Tests use a boundary-value cross product and seeded pseudorandom inputs with both incoming carry states. Legacy adjustments cover every AL, CF and AF combination. For CMP and TEST the app shows an intermediate calculation, so the suite compares that display to a separate subtraction or AND and compares the actual instruction flags to hardware.

Across **850,976 CPU observations**, the suite checked 2,322,742 defined flags, 1,303,220 preserved flags and 1,479,894 undefined flag slots. It verifies that undefined slots are marked unknown regardless of the physical CPU's incidental output. The suite checked 7,112,786 known jump outcomes against SETcc. Separate tests checked all 1,024 combinations of clear, set, preserved and undefined states across the five flags used by the 16 jump conditions. The 236 expected division fault cases were checked in software without deliberately faulting the processor.

## Converter and interface

The Rust test suite covers the five calculator modes, both byte orders, all ten converter actions, individual bit positions, bases 2–36, signed bounds, ASCII escapes, rounding ties and invalid input. The converter matched the previous Rust implementation on 400,000 floating-point displays and 400,000 decimal inputs across binary32 and binary64. The same comparison passed with Microsoft’s [legacy rounding option](https://learn.microsoft.com/en-us/cpp/c-runtime-library/reference/snprintf-snprintf-snprintf-l-snwprintf-snwprintf-l?view=msvc-170) enabled. The suite also checked 80,000 outputs and 80,000 inputs against the Windows C runtime. NaNs were checked by classification. Use the hex view to inspect the exact NaN payload.

The desktop suite runs the release executable and interacts with its Win32 controls. It passed 96 checks for arithmetic, incoming flags, architecture changes, comparison conditions, decimal rounding, errors and transfers between tabs. A further 20 cycles of tab, architecture and theme changes showed no growth in GDI or USER object counts. Layout tests cover control bounds, command IDs, the five instruction palettes and flag and branch labels.

The x86 HEX example `63 + 1` returns `0x64`, decimal 100. CF, PF, AF, ZF, SF and OF are all zero. The low byte has three set bits, giving odd parity. The ASCII preview shows `d·······` in little endian and `·······d` in big endian at 64 bits. The seven dots stand for zero bytes in this example. The switch preserves the underlying number.

## Reproduction and scope

Run `.\build.ps1 -Test` for the arithmetic, interface and converter suite. The optional `.\check-cpu.ps1` and `.\check-arm.ps1` scripts provide the native x86 and emulated ARM comparisons. See [build requirements](docs/build.md) for dependencies.

The checks cover the listed operations and sampled inputs. ARM validation used emulation, with no physical ARM device involved. The ARM calculator models integer register operations in A32 ARM state and A64. Thumb, floating-point instructions and SIMD are outside this scope. The x86 division interface extends operand A automatically and accepts no separate upper dividend.

## Release checksum

The Windows x64 executable for version 1.1.0 is **126,464 bytes** (123.5 KiB). From the folder containing the extracted executable, run the following command in PowerShell.

```powershell
Get-FileHash -Algorithm SHA256 -LiteralPath .\AsmCalculator.exe
```

The SHA-256 digest should match the value below.

```text
03B05923A4E6FAECB3C308F7FA818E306FBC5324D0F0DABD719138968889AB2E
```

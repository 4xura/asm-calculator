<img src="docs/images/asm-calculator.png" width="72" height="72" alt="ASM Calculator icon">

# ASM Calculator

ASM Calculator is a portable x86 and ARM calculator for Windows, written in Rust with a native Win32 interface. Inspect CPU flags and branch conditions, convert numbers in any base from 2 to 36, and edit individual bits in 32-bit or 64-bit values.

## Get started

**Version 1.1.0** · **Windows x64** · **123.5 KiB** executable

**[Download for Windows x64](https://github.com/4xura/asm-calculator/releases/download/v1.1.0/asm-calculator-1.1.0-windows-x64.zip)** · [Release notes](https://github.com/4xura/asm-calculator/releases/tag/v1.1.0) · [SHA-256 checksums](https://github.com/4xura/asm-calculator/releases/download/v1.1.0/SHA256SUMS.txt)

Extract the ZIP and open `AsmCalculator.exe`. The app runs offline on Windows 10 (version 1607 or later) or Windows 11. You can copy the executable anywhere. No installer or separate runtime is required.

The [full project archive](https://github.com/4xura/asm-calculator/releases/download/v1.1.0/asm-calculator-1.1.0-project.zip) includes the same executable in `bin\`, the Rust source, and the test suite. [Build from source](docs/build.md) · [Verify the executable](VALIDATION.md#release-checksum)

## 1. Read the result and flags

Open **Calculator** with **x86**, **64-bit**, **HEX**, and **ADD** selected. The default operands are `7FFFFFFFFFFFFFFF` in **A** and `1` in **B**.

![The 64-bit x86 sum is 8000000000000000 with OF set and CF clear](docs/images/x86-64.png)

The sum exceeds the largest signed 64-bit integer, so the overflow flag (**OF**) is set and **JO** is taken. The unsigned sum still fits, so the carry flag (**CF**) stays clear. Hover over a jump to see its condition.

<details>
<summary>What changes in 32-bit mode?</summary>

Select **32-bit**. The low 32 bits of **A** are `FFFFFFFF`. Adding `1` gives zero and sets both **CF** and **ZF**.

Switch back to **64-bit** to restore the original operands. If you edit a value in 32-bit mode, the upper 32 bits of that value become zero.

</details>

### Compare the same sum on ARM

Keep the 64-bit operands and switch to **ARM** with `Ctrl+I`. Select **ADDS** with all four **Input** flags clear. The result is still `8000000000000000`. ARM sets **N** for the negative result and **V** for signed overflow.

![ARM ADDS sets N and V while Z and C remain clear](docs/images/a64-x64.png)

Select **ADD** to keep the input flags unchanged. For 32-bit operations, choose **A64** for W registers or **A32** for ARM-state R registers. [ARM instructions and flags](docs/arm.md)

## 2. Compare byte orders

Select **Convert** above the result. In **Converter**, select **32-bit** and **LE**, then enter `41424344` in **Hex**.

![Little-endian view of 41424344 with bytes 44 43 42 41 and ASCII text DCBA](docs/images/byte-order.png)

Press `Ctrl+E` to switch to **BE**. The number stays the same while the **Bytes** and **ASCII** rows change.

| Byte order | Bytes | ASCII |
| --- | --- | --- |
| **LE** · Least significant byte first | `44 43 42 41` | `DCBA` |
| **BE** · Most significant byte first | `41 42 43 44` | `ABCD` |

To reverse the bytes in the number itself, use **BSWAP**. It changes `41424344` to `44434241`.

## 3. Edit a bit

With **BE** selected and `41424344` in **Hex**, find the **7–0** group in the **Bit editor**. Click the third bit from the left (bit 5). The last byte changes from `44` to `64`, turning `ABCD` into `ABCd`.

![Bit 5 set in the low byte, giving 41 42 43 64 and ASCII text ABCd](docs/images/bit-editor.png)

Select **Send to A** or **Send to B** to reuse `41424364` in the calculator.

<details>
<summary>Keyboard shortcuts</summary>

| Shortcut | Action |
| --- | --- |
| `Ctrl+1` / `Ctrl+2` | Open Calculator / Converter |
| `Ctrl+I` | Switch between x86 and ARM |
| `Ctrl+3` / `Ctrl+6` | Select 32-bit / 64-bit mode |
| `Ctrl+E` | Switch byte order |
| `Ctrl+W` | Swap A and B in Calculator |
| `Ctrl+Shift+C` | Copy the current hexadecimal value |
| `Enter` | Move between operands or format the active converter field |
| `Esc` | Restore the last valid converter value after an input error |
| `F1` | Open quick help |

</details>

[x86 instructions](docs/reference.md#instructions) · [ARM instructions](docs/arm.md) · [Converter](docs/reference.md#converter) · [Light and dark themes](docs/reference.md#window-controls) · [Build and test](docs/build.md) · [Validation](VALIDATION.md)

# ASM Calculator reference

[Quick start](../README.md) · [Calculator](#calculator) · [x86 flags](#flags-and-jumps) · [x86 instructions](#instructions) · [ARM reference](arm.md) · [Converter](#converter)

## Calculator

Select **x86** or **ARM** in the toolbar, or press **Ctrl+I**. The calculator keeps your operands and recalls the last instruction for each architecture when it is available at the selected width. Both architectures share the [converter](#converter).

Choose **HEX** or **DEC** for both operands. Enter **A** and **B**, then select an instruction. Results update as you type. Instructions that use only **A** dim the **B** field.

- Hexadecimal input accepts an optional `0x` prefix. Use spaces or underscores to group digits.
- Decimal input accepts signed and unsigned integers. Negative inputs use two’s complement.
- **Swap** exchanges the operands. **Clear** resets both operands and the input flags to zero and restores the double-shift count to one.
- **→ A** and **→ B** replace an operand with the current result. **Convert** opens the result in Converter. The arrows beside each input open that operand instead.
- Click a displayed value to copy it, or focus it and press **Enter** or **Space**. Hexadecimal and binary values copy without separators.

### Word size

Both tabs share the word size. Each launch starts in **x86**, **64-bit** mode. Select **32-bit** to work with the low 32 bits of each value. In ARM mode, the 32-bit view offers both [A64 and A32](arm.md#operand-width).

| Width | Signed range | Unsigned range |
| --- | --- | --- |
| 32-bit | −2,147,483,648 to 2,147,483,647 | 0 to 4,294,967,295 |
| 64-bit | −9,223,372,036,854,775,808 to 9,223,372,036,854,775,807 | 0 to 18,446,744,073,709,551,615 |

Switching back restores the upper half of each unedited value. Editing a value in 32-bit mode clears its upper half. For example, entering `FFFFFFFF` in 32-bit mode produces `00000000FFFFFFFF` when you switch to 64-bit mode.

## Flags and jumps

Each calculation evaluates one instruction independently. In **x86** mode, set **CF in** to supply a carry or borrow. In 32-bit mode, **AF in** supplies the auxiliary carry for **DAA** and **DAS**. For **ARM**, see [NZCV flags and conditions](arm.md#flags-and-conditions).

| Flag | Name | How to read it |
| --- | --- | --- |
| **CF** | Carry | For addition, the unsigned sum exceeded the word size. For subtraction, a borrow was needed. |
| **PF** | Parity | The low byte of the result contains an even number of set bits. |
| **AF** | Auxiliary carry | A carry or borrow crossed the boundary between bits 3 and 4. |
| **ZF** | Zero | The result is zero. For bit scans, the source is zero. |
| **SF** | Sign | The sign bit of the result is set. |
| **OF** | Overflow | A signed arithmetic result fell outside the representable range. |

These are the usual arithmetic meanings. Some instructions use flags differently. For example, **BT** copies the selected bit into **CF**.

For a valid operation, a flag shows `1` when set and `0` when clear. A dash (`–`) means the flag is unchanged and its prior value is unknown. The calculator can show a preserved **CF** directly because **CF in** supplies its value. A question mark (`?`) means the instruction leaves the flag undefined.

The **Conditional jumps** panel shows which branches the current flags would take. Hover over a jump to see its condition. A question mark indicates that the known flags do not determine the outcome.

For a signed and unsigned comparison, select **32-bit**, **HEX**, and **CMP**. Enter `FFFFFFFF` in **A** and `1` in **B**. **JB** is skipped because 4,294,967,295 is above 1. **JL** is taken because −1 is less than 1.

## Instructions

The **x86** palette supports 46 instructions, with 44 available at each width. Hover over an instruction for a short description. The [ARM palette](arm.md#instructions) has its own register operations and flag rules.

| Operation | Instructions | Inputs and results |
| --- | --- | --- |
| Arithmetic | `ADD` `ADC` `SUB` `SBB` | Add B to A or subtract B from A. ADC adds **CF in** and SBB subtracts it. |
| Unary arithmetic | `INC` `DEC` `NEG` | Increment, decrement or negate A. INC and DEC preserve CF. |
| Comparison | `CMP` `TEST` | Inspect the flags and the temporary result of A − B or A AND B. The operands stay intact. |
| Multiplication | `MUL` `IMUL` | Multiply as unsigned or signed integers. The main result holds the low half and **High 32** or **High 64** holds the upper half. |
| Division | `DIV` `IDIV` | Divide A by B and display the quotient and remainder. DIV zero-extends A and IDIV sign-extends A. The upper dividend is automatic. |
| Logic | `AND` `OR` `XOR` `NOT` | Combine corresponding bits of A and B, or invert A with NOT. |
| Shifts | `SHL` `SHR` `SAR` | Shift A by B positions. SHL also covers SAL. SHR fills with zeros and SAR copies the sign bit. |
| Rotates | `ROL` `ROR` `RCL` `RCR` | Rotate A by B positions. RCL and RCR include CF in the rotation. |
| Double shifts | `SHLD` `SHRD` | Shift A, filling the vacated positions from B. Enter the shift distance in the decimal **Count** field. |
| Bit tests | `BT` `BTS` `BTR` `BTC` | Read bit B of A into CF. BTS sets that bit, BTR clears it and BTC toggles it. |
| Bit scans | `BSF` `BSR` | Find the lowest or highest set bit. A zero source sets ZF and leaves the destination undefined. |
| Bit counts | `POPCNT` `LZCNT` `TZCNT` | Count set bits, leading zeros or trailing zeros in A. |
| Lowest set bit | `BLSI` `BLSR` | Isolate or clear the lowest set bit of A. |
| Byte reversal | `BSWAP` | Reverse the order of the four or eight bytes in A. |
| Sign extension | `CBW` `CWDE` `CDQE` | Extend AL to AX, AX to EAX or EAX to RAX. CDQE requires 64-bit mode. |
| Sign extension into a register pair | `CWD` `CDQ` `CQO` | View the upper register DX, EDX or RDX as the main result and the lower register underneath. CQO requires 64-bit mode. |
| Packed decimal | `DAA` `DAS` | In 32-bit mode, enter the byte from a preceding addition or subtraction in the low byte of A. Set **CF in** and **AF in** to match that operation. |

Shift and rotate counts and bit indexes use the low five bits in 32-bit mode and the low six bits in 64-bit mode. A count of 32 therefore shifts a 32-bit value by zero positions. In **HEX** mode, enter `10` in **B** for a count of 16.

See the [Intel instruction set reference, volume 2](https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html) for instruction-specific flag behavior.

## Converter

Edit any field to update the other representations of the same 32-bit or 64-bit value. Use the copy button at the end of a row to copy that representation. **Send to A** and **Send to B** return to the calculator with the selected operand updated.

| Field | Format |
| --- | --- |
| **Hex** | Up to 8 or 16 hexadecimal digits, with an optional `0x` prefix. |
| **Unsigned** / **Signed** | Decimal interpretations of the same bits. |
| **Binary** | 32 or 64 bits, grouped in bytes for display. The copy button returns a continuous string of digits. |
| **Base** | An unsigned integer in any base from 2 through 36. Letters A–Z represent digits 10–35. |
| **Float** / **Double** | IEEE 754 binary32 or binary64. For example, in 32-bit mode, hexadecimal `3F800000` represents the floating-point value `1`. Use **Hex** to preserve an exact NaN payload. |
| **Bytes** | Pairs of hexadecimal digits in the selected byte order. |
| **ASCII** | Up to four or eight bytes. Use `\xNN` for a byte and `\\` for a literal backslash. |

Press **Enter** to format the active field. If an entry is invalid, press **Esc** to restore the last valid value.

### Byte order

**LE** starts with the least significant byte. **BE** starts with the most significant byte. This setting affects byte and ASCII input, display and copying on both tabs. The number, flags and bit indexes stay the same.

Short entries fill the low end of the number. For example, entering `41 42` in **Bytes** produces `0x4241` in LE and `0x4142` in BE. Unused high bytes are zero.

The calculator uses a dot (`·`) for each nonprinting byte. For a 32-bit value of `0x64`, the preview shows `d···` in LE and `···d` in BE. Hover over the preview to see the bytes and the escaped text that a click will copy.

### Bit editor

Each group shows its bit indexes and hexadecimal byte value. Bit 0 is the rightmost bit. Click a bit to toggle it or hover to see its index and mask.

- **SHL**, **SHR**, **SAR**, **ROL** and **ROR** move the value one bit at a time.
- **NOT** flips every bit. **REV bits** reverses the order of all bits. **BSWAP** reverses only the order of the bytes.
- **− 1** and **+ 1** decrement or increment the value, wrapping at the word boundary.

## Window controls

Use the pin to keep the window above other applications. Select the sun or moon to switch themes. Press **F1** for quick help.

| View | 64-bit | 32-bit |
| --- | --- | --- |
| x86 | [Dark](images/x86-64.png) · [Light](images/x86-64-light.png) | [Dark](images/x86-32.png) · [Light](images/x86-32-light.png) |
| ARM · A64 | [Dark](images/a64-x64.png) · [Light](images/a64-x64-light.png) | [Dark](images/a64-w32.png) · [Light](images/a64-w32-light.png) |
| ARM · A32 | — | [Dark](images/a32.png) · [Light](images/a32-light.png) |
| Converter | [Dark](images/converter-64.png) · [Light](images/converter-64-light.png) | [Dark](images/converter-32.png) · [Light](images/converter-32-light.png) |

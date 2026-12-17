# ARM instructions and flags

[Quick start](../README.md) · [Flags and conditions](#flags-and-conditions) · [Instructions](#instructions) · [x86 reference](reference.md#instructions)

Select **ARM** in the toolbar or press **Ctrl+I** to switch architectures. The calculator evaluates ARM integer operations in software on x64 Windows. No ARM hardware is required.

## Operand width

Choose the word size in the toolbar. At **32-bit**, use the **A32** and **A64** buttons in the instruction panel to select the instruction set.

| Word size | Instruction set | Register view |
| --- | --- | --- |
| 64-bit | A64 | 64-bit X registers |
| 32-bit | A64 | 32-bit W registers, the low halves of X registers |
| 32-bit | A32 | 32-bit R registers (ARMv7, ARM state) |

For example, select **32-bit**, **DEC**, and **LSL**. Enter `1` in **A** and `32` in **B**. **A64** reduces the shift count modulo 32 and returns `1`. **A32** uses the low eight bits of B as the count, so the shift moves the set bit out of the word and returns `0`. See the [A64 shift rules](https://developer.arm.com/-/media/Files/pdf/graphics-and-multimedia/ARMv8_InstructionSetOverview.pdf#page=21) and [ARMv7 register-controlled shifts](https://www.cs.utexas.edu/~simon/378/resources/ARMv7-AR_TRM.pdf#page=323).

## Flags and conditions

Set **N**, **Z**, **C**, and **V** under **Input** to choose the flags before the instruction runs. Each calculation starts from these settings. Changing instructions leaves the input flags intact.

| Flag | Meaning after arithmetic |
| --- | --- |
| **N** · Negative | The top bit of the result is set. |
| **Z** · Zero | The result is zero. |
| **C** · Carry | Addition produced a carry, or subtraction completed without a borrow. |
| **V** · Overflow | The signed result fell outside the selected width’s range. |

**ADD** preserves the input flags. **ADDS** computes the same sum and updates all four flags. **ADC** adds the incoming C to the sum. **SBC** subtracts an extra one when C is clear. For example, with A = `5` and B = `3`, **SBC** returns `2` with C set and `1` with C clear.

The branch display uses the resulting flags. For example, after **CMP**, **HI** means A is greater than B as unsigned integers, while **GT** compares them as signed integers.

| Conditions | First condition holds when | Second condition holds when |
| --- | --- | --- |
| EQ / NE | Z = 1 | Z = 0 |
| CS / CC | C = 1 | C = 0 |
| MI / PL | N = 1 | N = 0 |
| VS / VC | V = 1 | V = 0 |
| HI / LS | C = 1 and Z = 0 | C = 0 or Z = 1 |
| GE / LT | N = V | N ≠ V |
| GT / LE | Z = 0 and N = V | Z = 1 or N ≠ V |

### Conditional select

In **A64**, choose a condition under **Conditional select**. All four instructions return A when the input flags satisfy the condition. Otherwise, **CSEL** returns B, **CSINC** returns B + 1, **CSINV** inverts every bit of B, and **CSNEG** returns −B. The flags stay unchanged.

## Instructions

The table lists the buttons available in each calculator mode.

| Operation | Both palettes | A64 palette only | A32 palette only |
| --- | --- | --- | --- |
| Arithmetic | `ADD` `ADDS` `ADC` `ADCS` `SUB` `SUBS` `SBC` `SBCS` | `NEG` `NEGS` `NGC` `NGCS` | `RSB` `RSBS` `RSC` `RSCS` |
| Logic and comparison | `AND` `ANDS` `ORR` `EOR` `BIC` `BICS` `MVN` `CMP` `CMN` `TST` | `ORN` `EON` | `ORRS` `EORS` `TEQ` |
| Shifts and rotates | `LSL` `LSR` `ASR` `ROR` | — | `LSLS` `LSRS` `ASRS` `RORS` |
| Multiply and divide | `MUL` `UDIV` `SDIV` | `MNEG` | `MULS` |
| Bits and bytes | `CLZ` `RBIT` `REV` `REV16` `SXTB` `SXTH` | `CLS` `REV32` (64-bit) `UXTB` (32-bit) | `REVSH` |
| Conditional select | — | `CSEL` `CSINC` `CSINV` `CSNEG` | — |

- **CMP**, **CMN**, **TST**, and **TEQ** show the temporary result of subtraction, addition, AND, or XOR respectively.
- **Logical operations** use an unshifted second operand. In A64, **ANDS**, **BICS**, and **TST** update N and Z from the result and clear C and V. In A32, flag-setting logical operations and **MULS** update N and Z while preserving C and V.
- **Shifts** take the count from B. A64 uses the low five bits for W registers or six for X registers. A32 uses the low byte. Its flag-setting shifts update N and Z, preserve V, and copy the last bit shifted out into C. A zero count preserves C.
- **UDIV** and **SDIV** return the quotient. The calculator models division with traps disabled, so a zero divisor returns zero.
- **REV** reverses bytes across the word. **REV16** and **REV32** reverse bytes within each 16-bit or 32-bit group. **RBIT** reverses all bits.

For register and flag semantics, see Arm’s [instruction set guide](https://developer.arm.com/-/media/Arm%20Developer%20Community/PDF/Learn%20the%20Architecture/Armv8-A%20Instruction%20Set%20Architecture.pdf) and [condition code reference](https://developer.arm.com/community/arm-community-blogs/b/architectures-and-processors-blog/posts/condition-codes-1-condition-flags-and-codes).

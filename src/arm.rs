//! Single-instruction A32 and A64 integer operations. A64 supports W and X operands.
use crate::{mask, signed};

const N: u8 = 8;
const Z: u8 = 4;
const C: u8 = 2;
const V: u8 = 1;
const NZ: u8 = N | Z;
const NZCV: u8 = NZ | C | V;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answer {
    pub value: u64,
    /// Output N, Z, C, V in bits 3..0, including preserved input flags.
    pub nzcv: u8,
    /// Which flags the instruction writes, even if their values do not change.
    pub written: u8,
}

const A32: &[&str] = &[
    "ADD ADDS ADC ADCS SUB SUBS SBC SBCS RSB RSBS RSC RSCS",
    "AND ANDS ORR ORRS EOR EORS BIC BICS CMP CMN TST TEQ",
    "LSL LSLS LSR LSRS ASR ASRS ROR RORS",
    "MUL MULS UDIV SDIV",
    "CLZ RBIT REV REV16 REVSH SXTB SXTH MVN",
];

const fn a64_groups(bits: &'static str) -> [&'static str; 6] {
    [
        "ADD ADDS ADC ADCS SUB SUBS SBC SBCS NEG NEGS NGC NGCS",
        "AND ANDS ORR EOR BIC BICS ORN EON CMP CMN TST MVN",
        "LSL LSR ASR ROR",
        "MUL MNEG UDIV SDIV",
        bits,
        "CSEL CSINC CSINV CSNEG",
    ]
}

const W32: [&str; 6] = a64_groups("CLZ CLS RBIT REV REV16 SXTB SXTH UXTB");
const X64: [&str; 6] = a64_groups("CLZ CLS RBIT REV REV16 SXTB SXTH REV32");

pub fn groups(width: u32, a32: bool) -> &'static [&'static str] {
    match (width, a32) {
        (32, true) => A32,
        (32, false) => &W32,
        (64, false) => &X64,
        _ => &[],
    }
}

// Sorted by mnemonic. One entry supplies both the operand count and tooltip.
use crate::instruction::{op, Instruction};
const INSTRUCTIONS: &[Instruction] = &[
    op("ADC", 2, "Add A, B and carry"),
    op("ADCS", 2, "Add A, B and carry"),
    op("ADD", 2, "Add A and B"),
    op("ADDS", 2, "Add A and B"),
    op("AND", 2, "Bitwise AND"),
    op("ANDS", 2, "Bitwise AND"),
    op("ASR", 2, "Arithmetic right shift by B"),
    op("ASRS", 2, "Arithmetic right shift by B"),
    op("BIC", 2, "Clear bits in A set in B"),
    op("BICS", 2, "Clear bits in A set in B"),
    op("CLS", 1, "Count leading sign bits"),
    op("CLZ", 1, "Count leading zero bits"),
    op("CMN", 2, "Compare A with −B · A + B"),
    op("CMP", 2, "Compare A and B · A − B"),
    op("CSEL", 2, "If true, A. Otherwise B"),
    op("CSINC", 2, "If true, A. Otherwise B + 1"),
    op("CSINV", 2, "If true, A. Otherwise NOT B"),
    op("CSNEG", 2, "If true, A. Otherwise −B"),
    op("EON", 2, "A XOR inverted B"),
    op("EOR", 2, "Bitwise exclusive OR"),
    op("EORS", 2, "Bitwise exclusive OR"),
    op("LSL", 2, "Shift A left by B"),
    op("LSLS", 2, "Shift A left by B"),
    op("LSR", 2, "Logical right shift by B"),
    op("LSRS", 2, "Logical right shift by B"),
    op("MNEG", 2, "Negate A × B · low word"),
    op("MUL", 2, "Multiply A and B · low word"),
    op("MULS", 2, "Multiply A and B · low word"),
    op("MVN", 1, "Invert every bit of A"),
    op("NEG", 1, "Negate A"),
    op("NEGS", 1, "Negate A"),
    op("NGC", 1, "−A − (1 − C)"),
    op("NGCS", 1, "−A − (1 − C)"),
    op("ORN", 2, "A OR inverted B"),
    op("ORR", 2, "Bitwise OR"),
    op("ORRS", 2, "Bitwise OR"),
    op("RBIT", 1, "Reverse the bits of A"),
    op("REV", 1, "Reverse the bytes of A"),
    op("REV16", 1, "Swap bytes in each halfword"),
    op("REV32", 1, "Reverse each 32-bit word's bytes"),
    op("REVSH", 1, "Swap low bytes and sign-extend"),
    op("ROR", 2, "Rotate A right by B"),
    op("RORS", 2, "Rotate A right by B"),
    op("RSB", 2, "Subtract A from B"),
    op("RSBS", 2, "Subtract A from B"),
    op("RSC", 2, "B − A − (1 − C)"),
    op("RSCS", 2, "B − A − (1 − C)"),
    op("SBC", 2, "A − B − (1 − C)"),
    op("SBCS", 2, "A − B − (1 − C)"),
    op("SDIV", 2, "Signed quotient of A / B"),
    op("SUB", 2, "Subtract B from A"),
    op("SUBS", 2, "Subtract B from A"),
    op("SXTB", 1, "Sign-extend the low byte"),
    op("SXTH", 1, "Sign-extend the low halfword"),
    op("TEQ", 2, "Test A XOR B"),
    op("TST", 2, "Test A AND B"),
    op("UDIV", 2, "Unsigned quotient of A / B"),
    op("UXTB", 1, "Zero-extend the low byte"),
];

fn info(op: &str) -> (u8, &'static str) {
    crate::instruction::info(INSTRUCTIONS, op, "Unknown ARM instruction")
}

pub fn unary(op: &str) -> bool {
    info(op).0 == 1
}

pub fn hint(op: &str) -> &'static str {
    info(op).1
}

/// EQ, NE, CS, CC, MI, PL, VS, VC, HI, LS, GE, LT, GT, LE in encoding order.
pub fn holds(condition: u8, nzcv: u8) -> bool {
    let (n, z, c, v) = (nzcv & N != 0, nzcv & Z != 0, nzcv & C != 0, nzcv & V != 0);
    match condition {
        0 => z,
        1 => !z,
        2 => c,
        3 => !c,
        4 => n,
        5 => !n,
        6 => v,
        7 => !v,
        8 => c && !z,
        9 => !c || z,
        10 => n == v,
        11 => n != v,
        12 => !z && n == v,
        13 => z || n != v,
        _ => false,
    }
}

/// Inputs are register values. For comparison/test instructions the displayed
/// value is the intermediate result used to compute the flags.
pub fn run(
    op: &str,
    a: u64,
    b: u64,
    width: u32,
    a32: bool,
    nzcv: u8,
    condition: u8,
) -> Result<Answer, &'static str> {
    if width != 32 && width != 64 {
        return Err("Select a 32-bit or 64-bit register.");
    }
    if a32 && width != 32 {
        return Err("A32 requires 32-bit registers.");
    }
    let full = mask(width);
    let sign = 1_u64 << (width - 1);
    let (a, b) = (a & full, b & full);
    let cin = nzcv & C != 0;
    let finish = |value: u64, written: u8, carry: bool, overflow: bool| {
        let value = value & full;
        let flags = (if value & sign != 0 { N } else { 0 })
            | (if value == 0 { Z } else { 0 })
            | (if carry { C } else { 0 })
            | (if overflow { V } else { 0 });
        Answer {
            value,
            written,
            nzcv: (nzcv & NZCV & !written) | (flags & written),
        }
    };
    let keep = |value| finish(value, 0, false, false);
    // Arm uses x + NOT(y) + carry for subtraction, so C=1 means no borrow.
    let add = |x: u64, y: u64, carry: bool, update: bool| {
        let sum = x as u128 + y as u128 + u128::from(carry);
        let low = sum as u64;
        let overflow = !(x ^ y) & (x ^ low) & sign != 0;
        finish(
            low,
            if update { NZCV } else { 0 },
            sum >> width != 0,
            overflow,
        )
    };
    // Unshifted A32 logic preserves carry and overflow. A64 clears them.
    let logic = |value| finish(value, if a32 { NZ } else { NZCV }, false, false);
    let answer = match op {
        "ADD" | "ADDS" | "CMN" => add(a, b, false, op != "ADD"),
        "ADC" | "ADCS" => add(a, b, cin, op == "ADCS"),
        "SUB" | "SUBS" | "CMP" => add(a, b ^ full, true, op != "SUB"),
        "SBC" | "SBCS" => add(a, b ^ full, cin, op == "SBCS"),
        "RSB" | "RSBS" if a32 => add(b, a ^ full, true, op == "RSBS"),
        "RSC" | "RSCS" if a32 => add(b, a ^ full, cin, op == "RSCS"),
        "NEG" | "NEGS" if !a32 => add(0, a ^ full, true, op == "NEGS"),
        "NGC" | "NGCS" if !a32 => add(0, a ^ full, cin, op == "NGCS"),

        "AND" => keep(a & b),
        "ANDS" | "TST" => logic(a & b),
        "BIC" => keep(a & !b),
        "BICS" => logic(a & !b),
        "ORR" => keep(a | b),
        "ORRS" if a32 => logic(a | b),
        "EOR" => keep(a ^ b),
        "EORS" | "TEQ" if a32 => logic(a ^ b),
        "ORN" if !a32 => keep(a | !b),
        "EON" if !a32 => keep(a ^ !b),
        "MVN" => keep(!a),

        "LSL" | "LSLS" | "LSR" | "LSRS" | "ASR" | "ASRS" | "ROR" | "RORS"
            if a32 || op.len() == 3 =>
        {
            let update = op.len() == 4;
            let count = (b as u32) & if a32 { 255 } else { width - 1 };
            if count == 0 {
                return Ok(finish(a, if update { NZ } else { 0 }, false, false));
            }
            // A32 counts may exceed the register width. Shifts by exactly
            // 32 still return the last displaced bit through C.
            let (value, carry) = match op {
                "LSL" | "LSLS" => (
                    if count < width { a << count } else { 0 },
                    count <= width && (a >> (width - count)) & 1 != 0,
                ),
                "LSR" | "LSRS" => (
                    if count < width { a >> count } else { 0 },
                    count <= width && (a >> (count - 1)) & 1 != 0,
                ),
                "ASR" | "ASRS" => (
                    (signed(a, width) >> count.min(width - 1)) as u64,
                    a >> (count - 1).min(width - 1) & 1 != 0,
                ),
                _ => {
                    let rotated = if width == 32 {
                        (a as u32).rotate_right(count) as u64
                    } else {
                        a.rotate_right(count)
                    };
                    (rotated, rotated & sign != 0)
                }
            };
            finish(value, if update { NZ | C } else { 0 }, carry, false)
        }

        "MUL" => keep(a.wrapping_mul(b)),
        "MULS" if a32 => finish(a.wrapping_mul(b), NZ, false, false),
        "MNEG" if !a32 => keep(a.wrapping_mul(b).wrapping_neg()),
        "UDIV" => keep(a.checked_div(b).unwrap_or(0)),
        "SDIV" => keep(if b == 0 {
            0
        } else {
            signed(a, width).wrapping_div(signed(b, width)) as u64
        }),
        "CLZ" => keep((a.leading_zeros() - (64 - width)) as u64),
        "CLS" if !a32 => {
            let normalized = if a & sign == 0 { a } else { a ^ full };
            keep((normalized.leading_zeros() - (64 - width) - 1) as u64)
        }
        "RBIT" => keep(a.reverse_bits() >> (64 - width)),
        "REV" => keep(a.swap_bytes() >> (64 - width)),
        "REV16" => keep(((a & 0x00ff_00ff_00ff_00ff) << 8) | ((a & 0xff00_ff00_ff00_ff00) >> 8)),
        "REV32" if width == 64 => keep(a.swap_bytes().rotate_left(32)),
        "REVSH" if a32 => keep((a as i16).swap_bytes() as u64),
        "SXTB" => keep(a as i8 as u64),
        "SXTH" => keep(a as i16 as u64),
        "UXTB" if !a32 && width == 32 => keep(a as u8 as u64),

        "CSEL" | "CSINC" | "CSINV" | "CSNEG" if !a32 => {
            if condition >= 14 {
                return Err("Choose a condition from EQ through LE.");
            }
            keep(if holds(condition, nzcv) {
                a
            } else {
                match op {
                    "CSINC" => b.wrapping_add(1),
                    "CSINV" => !b,
                    "CSNEG" => b.wrapping_neg(),
                    _ => b,
                }
            })
        }
        _ => return Err("Instruction unavailable in the selected ARM mode."),
    };
    Ok(answer)
}

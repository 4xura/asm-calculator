//! Integer calculator for x86 register operations at 32 and 64 bits.
//! Each operation is independent. Incoming CF is explicit. AF is used only by DAA/DAS.

use crate::{mask, signed};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Flag {
    Undefined,
    Kept,
    Clear,
    Set,
}

use Flag::{Clear, Kept, Set, Undefined};

#[derive(Copy, Clone, Debug)]
pub struct Answer {
    /// BSF/BSR of zero have an undefined destination but a defined zero flag.
    pub value: Option<u64>,
    /// Architectural order in the calculator: CF, PF, AF, ZF, SF, OF.
    pub flags: [Flag; 6],
    pub extra: Option<(&'static str, u64)>,
}

impl Flag {
    fn known(self) -> Option<bool> {
        match self {
            Set => Some(true),
            Clear => Some(false),
            Kept | Undefined => None,
        }
    }
}

fn flag(value: bool) -> Flag {
    if value {
        Set
    } else {
        Clear
    }
}

fn either(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    match (a, b) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

/// Paired conditions: E/NE, B/AE, BE/A, L/GE, LE/G, O/NO, S/NS, P/NP.
/// A known true operand resolves an OR even when the other flag is undefined.
pub fn branches(flags: [Flag; 6]) -> [Option<bool>; 16] {
    let [c, p, _, z, s, o] = flags.map(Flag::known);
    let less = s.zip(o).map(|(s, o)| s != o);
    let conditions = [z, c, either(c, z), less, either(z, less), o, s, p];
    core::array::from_fn(|i| conditions[i / 2].map(|v| v ^ (i % 2 == 1)))
}

const fn palette(last: &'static str) -> [&'static str; 6] {
    [
        "ADD ADC SUB SBB INC DEC NEG CMP MUL IMUL DIV IDIV",
        "AND OR XOR TEST NOT SHL SHR SAR ROL ROR RCL RCR",
        "SHLD SHRD",
        "BT BTS BTR BTC BSF BSR BSWAP POPCNT LZCNT TZCNT BLSI BLSR",
        "CBW CWDE CWD CDQ",
        last,
    ]
}

pub fn groups(width: u32) -> &'static [&'static str] {
    const G32: [&str; 6] = palette("DAA DAS");
    const G64: [&str; 6] = palette("CDQE CQO");
    if width == 32 {
        &G32
    } else {
        &G64
    }
}

// Sorted by mnemonic. One entry supplies both the operand count and tooltip.
use crate::instruction::{op, Instruction};
const INSTRUCTIONS: &[Instruction] = &[
    op("ADC", 2, "Add A, B and carry"),
    op("ADD", 2, "Add A and B"),
    op("AND", 2, "Bitwise AND"),
    op("BLSI", 1, "Isolate the lowest set bit"),
    op("BLSR", 1, "Clear the lowest set bit"),
    op("BSF", 1, "First set bit from the right"),
    op("BSR", 1, "First set bit from the left"),
    op("BSWAP", 1, "Reverse the byte order of A"),
    op("BT", 2, "Test bit B of A · see CF"),
    op("BTC", 2, "Test and flip bit B"),
    op("BTR", 2, "Test and clear bit B"),
    op("BTS", 2, "Test and set bit B"),
    op("CBW", 1, "Sign-extend AL into AX"),
    op("CDQ", 1, "Sign-extend EAX · showing EDX"),
    op("CDQE", 1, "Sign-extend EAX into RAX"),
    op("CMP", 2, "Compare A and B · difference only"),
    op("CQO", 1, "Sign-extend RAX · showing RDX"),
    op("CWD", 1, "Sign-extend AX · showing DX"),
    op("CWDE", 1, "Sign-extend AX into EAX"),
    op("DAA", 1, "Decimal adjust AL after addition"),
    op("DAS", 1, "Decimal adjust AL after subtraction"),
    op("DEC", 1, "Decrement A"),
    op("DIV", 2, "Unsigned quotient of A / B"),
    op("IDIV", 2, "Signed quotient of A / B"),
    op("IMUL", 2, "Signed product · low half"),
    op("INC", 1, "Increment A"),
    op("LZCNT", 1, "Count leading zero bits"),
    op("MUL", 2, "Unsigned product · low half"),
    op("NEG", 1, "Negate A"),
    op("NOT", 1, "Invert every bit of A"),
    op("OR", 2, "Bitwise OR"),
    op("POPCNT", 1, "Count set bits in A"),
    op("RCL", 2, "Rotate left through carry"),
    op("RCR", 2, "Rotate right through carry"),
    op("ROL", 2, "Rotate A left by B"),
    op("ROR", 2, "Rotate A right by B"),
    op("SAR", 2, "Arithmetic right shift by B"),
    op("SBB", 2, "Subtract B and borrow from A"),
    op("SHL", 2, "Shift A left by B (SAL)"),
    op("SHLD", 2, "Shift A left, filling from B"),
    op("SHR", 2, "Logical right shift by B"),
    op("SHRD", 2, "Shift A right, filling from B"),
    op("SUB", 2, "Subtract B from A"),
    op("TEST", 2, "Test A and B · AND only"),
    op("TZCNT", 1, "Count trailing zero bits"),
    op("XOR", 2, "Bitwise exclusive OR"),
];

fn info(op: &str) -> (u8, &'static str) {
    crate::instruction::info(INSTRUCTIONS, op, "")
}

pub fn unary(op: &str) -> bool {
    info(op).0 == 1
}

pub fn hint(op: &str) -> &'static str {
    info(op).1
}

fn preserved(carry: bool) -> [Flag; 6] {
    [flag(carry), Kept, Kept, Kept, Kept, Kept]
}

fn status(value: u64, sign: u64, cf: bool, af: Flag, of: Flag) -> [Flag; 6] {
    [
        flag(cf),
        flag((value as u8).count_ones() & 1 == 0),
        af,
        flag(value == 0),
        flag(value & sign != 0),
        of,
    ]
}

/// Return a single operation's result and flags. Double shifts read count.
/// All other shifts, rotates and bit tests use the low five or six bits of B.
pub fn run(
    op: &str,
    a: u64,
    b: u64,
    carry: bool,
    count: u32,
    width: u32,
    auxiliary: bool,
) -> Result<Answer, &'static str> {
    if !matches!(width, 32 | 64) {
        return Err("Choose 32-bit or 64-bit mode.");
    }
    let full = mask(width);
    let sign = 1u64 << (width - 1);
    let a = a & full;
    let b = b & full;
    let n = (if matches!(op, "SHLD" | "SHRD") {
        count
    } else {
        b as u32
    }) & (width - 1);
    let mut extra = None;

    let (value, flags) = match op {
        "ADD" | "ADC" | "SUB" | "SBB" | "INC" | "DEC" | "NEG" | "CMP" => {
            let step = matches!(op, "INC" | "DEC");
            let subtract = !matches!(op, "ADD" | "ADC" | "INC");
            let (x, y) = if step {
                (a, 1)
            } else if op == "NEG" {
                (0, a)
            } else {
                (a, b)
            };
            let c = u64::from(carry && matches!(op, "ADC" | "SBB"));
            let (v, cf, overflow) = if subtract {
                let v = x.wrapping_sub(y).wrapping_sub(c) & full;
                (v, x < y || (c == 1 && x == y), (x ^ y) & (x ^ v))
            } else {
                let v = x.wrapping_add(y).wrapping_add(c) & full;
                (v, v < x || (c == 1 && v == x), !(x ^ y) & (x ^ v))
            };
            let af = flag((x ^ y ^ v) & 16 != 0);
            let of = flag(overflow & sign != 0);
            (v, status(v, sign, if step { carry } else { cf }, af, of))
        }
        "MUL" | "IMUL" => {
            let product = if op == "MUL" {
                (a as u128) * (b as u128)
            } else {
                ((signed(a, width) as i128) * (signed(b, width) as i128)) as u128
            };
            let lo = product as u64 & full;
            let hi = (product >> width) as u64 & full;
            let overflow = flag(if op == "MUL" {
                hi != 0
            } else {
                product as i128 != signed(lo, width) as i128
            });
            extra = Some((if width == 32 { "High 32" } else { "High 64" }, hi));
            (
                lo,
                [
                    overflow, Undefined, Undefined, Undefined, Undefined, overflow,
                ],
            )
        }
        "DIV" | "IDIV" => {
            if b == 0 {
                return Err("Cannot divide by zero.");
            }
            let (q, rem) = if op == "DIV" {
                (a / b, a % b)
            } else {
                // A is sign-extended to the implicit double-width dividend.
                if a == sign && b == full {
                    return Err(if width == 32 {
                        "The signed quotient exceeds 32 bits."
                    } else {
                        "The signed quotient exceeds 64 bits."
                    });
                }
                let x = signed(a, width);
                let y = signed(b, width);
                ((x / y) as u64 & full, (x % y) as u64 & full)
            };
            extra = Some(("Remainder", rem));
            (q, [Undefined; 6])
        }
        "AND" | "TEST" | "OR" | "XOR" => {
            let v = match op {
                "OR" => a | b,
                "XOR" => a ^ b,
                _ => a & b,
            };
            (v, status(v, sign, false, Undefined, Clear))
        }
        "NOT" => (!a & full, preserved(carry)),
        "BSWAP" => (a.swap_bytes() >> (64 - width), preserved(carry)),
        "SHL" | "SHR" | "SAR" | "SHLD" | "SHRD" => {
            if n == 0 {
                (a, preserved(carry))
            } else {
                let cf = if matches!(op, "SHL" | "SHLD") {
                    (a >> (width - n)) & 1 != 0
                } else {
                    (a >> (n - 1)) & 1 != 0
                };
                let v = match op {
                    "SHL" => a << n,
                    "SHR" => a >> n,
                    "SAR" => (signed(a, width) >> n) as u64,
                    "SHLD" => (a << n) | (b >> (width - n)),
                    _ => (a >> n) | (b << (width - n)),
                } & full;
                let of = if n == 1 {
                    flag((a ^ v) & sign != 0)
                } else {
                    Undefined
                };
                (v, status(v, sign, cf, Undefined, of))
            }
        }
        "ROL" | "ROR" | "RCL" | "RCR" => {
            let through = matches!(op, "RCL" | "RCR");
            let left = matches!(op, "ROL" | "RCL");
            let mut cf = carry;
            let mut v = a;
            for _ in 0..n {
                let outgoing = v & (if left { sign } else { 1 }) != 0;
                let incoming = u64::from(if through { cf } else { outgoing });
                v = if left {
                    ((v << 1) & full) | incoming
                } else {
                    (v >> 1) | (incoming << (width - 1))
                };
                cf = outgoing;
            }
            let mut flags = preserved(cf);
            flags[5] = match n {
                0 => Kept,
                1 => flag((a ^ v) & sign != 0),
                _ => Undefined,
            };
            (v, flags)
        }
        "BT" | "BTS" | "BTR" | "BTC" => {
            let bit = 1u64 << n;
            let v = match op {
                "BTS" => a | bit,
                "BTR" => a & !bit,
                "BTC" => a ^ bit,
                _ => a,
            };
            (
                v,
                [
                    flag(a & bit != 0),
                    Undefined,
                    Undefined,
                    Kept,
                    Undefined,
                    Undefined,
                ],
            )
        }
        "BSF" | "BSR" => {
            if a == 0 {
                return Ok(Answer {
                    value: None,
                    flags: [Undefined, Undefined, Undefined, Set, Undefined, Undefined],
                    extra: None,
                });
            }
            let index = if op == "BSF" {
                a.trailing_zeros()
            } else {
                63 - a.leading_zeros()
            };
            (
                index as u64,
                [Undefined, Undefined, Undefined, Clear, Undefined, Undefined],
            )
        }
        "LZCNT" | "TZCNT" => {
            let zeros = if op == "LZCNT" {
                a.leading_zeros() - (64 - width)
            } else {
                a.trailing_zeros().min(width)
            };
            (
                zeros as u64,
                [
                    flag(a == 0),
                    Undefined,
                    Undefined,
                    flag(zeros == 0),
                    Undefined,
                    Undefined,
                ],
            )
        }
        "POPCNT" => (
            a.count_ones() as u64,
            [Clear, Clear, Clear, flag(a == 0), Clear, Clear],
        ),
        "BLSI" | "BLSR" => {
            let isolate = op == "BLSI";
            let v = a & if isolate {
                a.wrapping_neg()
            } else {
                a.wrapping_sub(1)
            };
            (
                v,
                [
                    flag((a != 0) == isolate),
                    Undefined,
                    Undefined,
                    flag(v == 0),
                    flag(v & sign != 0),
                    Clear,
                ],
            )
        }
        "CBW" => (
            (a & !0xffff) | (a as i8 as i16 as u16) as u64,
            preserved(carry),
        ),
        "CWDE" => ((a as i16 as i32 as u32) as u64, preserved(carry)),
        "CDQE" => {
            if width != 64 {
                return Err("CDQE requires 64-bit mode.");
            }
            (a as i32 as i64 as u64, preserved(carry))
        }
        "CWD" | "CDQ" | "CQO" => {
            let (bits, label, part) = match op {
                "CWD" => (16, "AX", u16::MAX as u64),
                "CDQ" => (32, "EAX", u32::MAX as u64),
                _ if width == 64 => (64, "RAX", u64::MAX),
                _ => return Err("CQO requires 64-bit mode."),
            };
            extra = Some((label, a & part));
            (
                if a & (1u64 << (bits - 1)) == 0 {
                    0
                } else {
                    part
                },
                preserved(carry),
            )
        }
        "DAA" | "DAS" => {
            if width != 32 {
                return Err("Decimal adjust requires 32-bit mode.");
            }
            // Only AL is adjusted. DAS can borrow on its low-nibble correction.
            let byte = a as u8;
            let low = byte & 15 > 9 || auxiliary;
            let high = byte > 0x99 || carry;
            let delta = 6 * u8::from(low) + 0x60 * u8::from(high);
            let v = if op == "DAS" {
                byte.wrapping_sub(delta)
            } else {
                byte.wrapping_add(delta)
            };
            let cf = high || (op == "DAS" && low && byte < 6);
            (
                (a & !255) | u64::from(v),
                status(u64::from(v), 128, cf, flag(low), Undefined),
            )
        }
        _ => return Err("Unknown x86 instruction."),
    };
    Ok(Answer {
        value: Some(value),
        flags,
        extra,
    })
}

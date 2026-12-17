//! Independent, dependency-free integer and flag checks for every ARM button.
use asm_calculator::arm::{groups, hint, holds, run, unary, Answer};
use std::collections::BTreeSet;

// Bit k of each mask is the outcome for NZCV=k. Order: EQ NE CS CC MI PL
// VS VC HI LS GE LT GT LE. This avoids reusing the calculator's predicates.
const TRUTH: [u16; 14] = [
    0xf0f0, 0x0f0f, 0xcccc, 0x3333, 0xff00, 0x00ff, 0xaaaa, 0x5555, 0x0c0c, 0xf3f3, 0xaa55, 0x55aa,
    0x0a05, 0xf5fa,
];

#[test]
fn all_conditions_for_all_flags() {
    for (cc, table) in TRUTH.iter().enumerate() {
        for flags in 0..16 {
            assert_eq!(
                holds(cc as u8, flags),
                table & (1 << flags) != 0,
                "condition {cc}, NZCV={flags:X}"
            );
        }
    }
}

#[test]
fn mode_boundaries_and_unsupported_instructions() {
    let mut all = BTreeSet::new();
    let unary_names = "NEG NEGS NGC NGCS MVN CLZ CLS RBIT REV REV16 REV32 REVSH SXTB SXTH UXTB";
    let profiles = [(32, true), (32, false), (64, false)];
    for (width, a32) in profiles {
        for group in groups(width, a32) {
            for op in group.split_whitespace() {
                all.insert(op);
                assert_ne!(hint(op), hint("INVALID"), "{op} description");
                assert_eq!(
                    unary(op),
                    unary_names.split_whitespace().any(|s| s == op),
                    "{op}"
                );
            }
        }
    }
    assert_eq!(all.len(), 58);
    for (width, a32) in profiles {
        let active: BTreeSet<_> = groups(width, a32)
            .iter()
            .flat_map(|g| g.split_whitespace())
            .collect();
        for &op in &all {
            assert_eq!(
                run(op, 1, 2, width, a32, 0, 0).is_ok(),
                active.contains(op),
                "width={width}, A32={a32}, {op}"
            );
        }
        assert!(run("INVALID", 1, 2, width, a32, 0, 0).is_err());
    }
    assert!(groups(64, true).is_empty());
    assert!(run("ADD", 1, 2, 64, true, 0, 0).is_err());
    assert!(run("ADD", 1, 2, 16, false, 0, 0).is_err());
    for invalid in [14, 15, 255] {
        assert!(run("CSEL", 1, 2, 64, false, 0, invalid).is_err());
    }
}

fn reversed_lanes(a: u64, bytes: usize) -> u64 {
    let mut data = a.to_le_bytes();
    for chunk in data.chunks_exact_mut(bytes) {
        chunk.reverse();
    }
    u64::from_le_bytes(data)
}

fn exercise(width: u32, a32: bool) {
    let modulus = 1_i128 << width;
    let limit = modulus / 2;
    let mask = (modulus - 1) as u64;
    let top = limit as u64;
    let signed = |x: u64| {
        if x < top {
            x as i128
        } else {
            x as i128 - modulus
        }
    };
    let edges = [
        0,
        1,
        2,
        7,
        8,
        15,
        16,
        31,
        32,
        33,
        63,
        64,
        65,
        127,
        128,
        255,
        256,
        257,
        0x7fff,
        0x8000,
        0x0123_4567_89ab_cdef,
        0xaaaa_aaaa_aaaa_aaaa,
        top - 1,
        top,
        top + 1,
        mask - 1,
        mask,
    ];
    let mut rng = u64::from(width) + 9403;
    let mut next = || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        rng
    };
    let mut exercised = BTreeSet::new();
    let pairs = edges
        .iter()
        .flat_map(|&a| edges.iter().map(move |&b| (a, b)));
    let random = (0..384).map(|_| (next(), next()));
    for (i, (raw_a, raw_b)) in pairs.chain(random).enumerate() {
        // Preserve the high bits in the inputs to check register truncation.
        let (a, b) = (raw_a & mask, raw_b & mask);
        let (sa, sb) = (signed(a), signed(b));
        let (ua, ub) = (a as i128, b as i128);
        let binary = format!("{a:0w$b}", w = width as usize);
        let reverse: String = binary.chars().rev().collect();
        let reverse_bits = u64::from_str_radix(&reverse, 2).unwrap();
        let rev16 = reversed_lanes(a, 2);
        let sign_digit = if a >= top { '1' } else { '0' };
        let count = b % if a32 { 256 } else { width as u64 };

        // The reference shifts one bit at a time, including shifts longer
        // than the register. The last displaced bit is the candidate carry.
        let (mut left, mut right, mut arith, mut rotate) = (a, a, a, a);
        let mut carry_bits = [false; 4];
        for _ in 0..count {
            carry_bits = [left >= top, right & 1 != 0, arith & 1 != 0, rotate & 1 != 0];
            left = (left << 1) & mask;
            right >>= 1;
            arith = (arith >> 1) | (arith & top);
            rotate = (rotate >> 1) | if carry_bits[3] { top } else { 0 };
        }

        for seed in [(i & 15) as u8, (!i & 15) as u8] {
            let carry = i128::from((seed >> 1) & 1);
            let borrow = 1 - carry;
            let mut check = |op: &'static str, exact: i128, written: u8, cv: u8, cc: u8| {
                exercised.insert(op);
                let value = exact.rem_euclid(modulus) as u64;
                let nz = if value == 0 {
                    4
                } else if value >= top {
                    8
                } else {
                    0
                };
                let nzcv = (seed & !written) | ((nz | cv) & written);
                let expected = Answer {
                    value,
                    nzcv,
                    written,
                };
                assert_eq!(
                    run(op, raw_a, raw_b, width, a32, seed, cc),
                    Ok(expected),
                    "{op} A={a:X} B={b:X} NZCV={seed:X} cc={cc}, width={width}, A32={a32}"
                );
            };

            // i128 can hold both full-width sums, differences, and signed products
            // of two 64-bit inputs. Determine carry and overflow before truncation.
            let mut pair = |op, set, alias, u: i128, s: i128, sub: bool| {
                let c = if sub { u >= 0 } else { u >= modulus };
                let v = !(-limit..limit).contains(&s);
                let cv = 2 * u8::from(c) + u8::from(v);
                check(op, u, 0, 0, 0);
                check(set, u, 15, cv, 0);
                if let Some(compare) = alias {
                    check(compare, u, 15, cv, 0);
                }
            };
            pair("ADD", "ADDS", Some("CMN"), ua + ub, sa + sb, false);
            pair("ADC", "ADCS", None, ua + ub + carry, sa + sb + carry, false);
            pair("SUB", "SUBS", Some("CMP"), ua - ub, sa - sb, true);
            pair(
                "SBC",
                "SBCS",
                None,
                ua - ub - borrow,
                sa - sb - borrow,
                true,
            );
            if a32 {
                pair("RSB", "RSBS", None, ub - ua, sb - sa, true);
                pair(
                    "RSC",
                    "RSCS",
                    None,
                    ub - ua - borrow,
                    sb - sa - borrow,
                    true,
                );
            } else {
                pair("NEG", "NEGS", None, -ua, -sa, true);
                pair("NGC", "NGCS", None, -ua - borrow, -sa - borrow, true);
            }

            let logic = if a32 { 12 } else { 15 };
            for (op, value, writes) in [
                ("AND", ua & ub, 0),
                ("ANDS", ua & ub, logic),
                ("TST", ua & ub, logic),
                ("BIC", ua & !ub, 0),
                ("BICS", ua & !ub, logic),
                ("ORR", ua | ub, 0),
                ("EOR", ua ^ ub, 0),
                ("MVN", !ua, 0),
                ("MUL", sa * sb, 0),
                ("SDIV", sa.checked_div(sb).unwrap_or(0), 0),
                ("UDIV", ua.checked_div(ub).unwrap_or(0), 0),
                (
                    "CLZ",
                    (binary.len() - binary.trim_start_matches('0').len()) as i128,
                    0,
                ),
                ("RBIT", reverse_bits as i128, 0),
                ("REV", reversed_lanes(a, width as usize / 8) as i128, 0),
                ("REV16", rev16 as i128, 0),
                ("SXTB", (ua & 127) - (ua & 128), 0),
                ("SXTH", (ua & 32767) - (ua & 32768), 0),
            ] {
                check(op, value, writes, 0, 0);
            }
            if a32 {
                check("ORRS", ua | ub, 12, 0, 0);
                check("EORS", ua ^ ub, 12, 0, 0);
                check("TEQ", ua ^ ub, 12, 0, 0);
                check("MULS", sa * sb, 12, 0, 0);
                let low = rev16 as i128;
                check("REVSH", (low & 32767) - (low & 32768), 0, 0, 0);
            } else {
                check("ORN", ua | !ub, 0, 0, 0);
                check("EON", !(ua ^ ub), 0, 0, 0);
                check("MNEG", -sa * sb, 0, 0, 0);
                let cls = binary.len() - binary.trim_start_matches(sign_digit).len() - 1;
                check("CLS", cls as i128, 0, 0, 0);
                if width == 64 {
                    check("REV32", reversed_lanes(a, 4) as i128, 0, 0, 0);
                } else {
                    check("UXTB", ua % 256, 0, 0, 0);
                }
                for (cc, table) in TRUTH.iter().enumerate() {
                    let take_a = table & (1 << seed) != 0;
                    for (name, other) in [
                        ("CSEL", ub),
                        ("CSINC", ub + 1),
                        ("CSINV", !ub),
                        ("CSNEG", -ub),
                    ] {
                        check(name, if take_a { ua } else { other }, 0, 0, cc as u8);
                    }
                }
            }

            for ((name, set, value), last) in [
                ("LSL", "LSLS", left),
                ("LSR", "LSRS", right),
                ("ASR", "ASRS", arith),
                ("ROR", "RORS", rotate),
            ]
            .into_iter()
            .zip(carry_bits)
            {
                check(name, value as i128, 0, 0, 0);
                if a32 {
                    check(
                        set,
                        value as i128,
                        if count == 0 { 12 } else { 14 },
                        2 * u8::from(last),
                        0,
                    );
                }
            }
        }
    }
    let buttons: Vec<_> = groups(width, a32)
        .iter()
        .flat_map(|g| g.split_whitespace())
        .collect();
    assert_eq!(buttons.len(), 44);
    assert_eq!(exercised, buttons.into_iter().collect());
}

#[test]
fn a32_results_and_flags() {
    exercise(32, true);
}

#[test]
fn a64_w_results_and_flags() {
    exercise(32, false);
}

#[test]
fn a64_x_results_and_flags() {
    exercise(64, false);
}

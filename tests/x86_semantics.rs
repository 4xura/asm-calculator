//! Portable semantic tests for the x86 calculator. No machine instructions or
//! optional fixtures are required by these tests.

use asm_calculator::x86::{branches, groups, hint, run, unary, Answer, Flag};
use std::collections::BTreeSet;
use Flag::{Clear, Kept, Set, Undefined};

fn eval(op: &str, a: u64, b: u64, width: u32) -> Answer {
    run(op, a, b, false, 1, width, false).unwrap()
}

fn f(value: bool) -> Flag {
    if value {
        Set
    } else {
        Clear
    }
}

fn word(width: u32) -> u64 {
    u64::MAX >> (64 - width)
}

// Independent mathematical interpretation in a wider signed type.
fn sx(value: u64, width: u32) -> i128 {
    let modulus = 1i128 << width;
    let x = i128::from(value);
    if x >= modulus / 2 {
        x - modulus
    } else {
        x
    }
}

#[test]
fn instruction_coverage_and_mode_selection() {
    let mut all = BTreeSet::new();
    for width in [32, 64] {
        let palette = groups(width);
        assert_eq!(palette.len(), 6);
        let mut ops = BTreeSet::new();
        for name in palette.iter().flat_map(|s| s.split_whitespace()) {
            assert!(ops.insert(name), "duplicate command {name}");
            all.insert(name);
            assert!(!hint(name).is_empty());
            let result = eval(name, 0x8000_3482, 3, width);
            assert!(result.value.is_some());
            if unary(name) {
                let other = eval(name, 0x8000_3482, 0xff, width);
                assert_eq!(
                    (other.value, other.flags, other.extra),
                    (result.value, result.flags, result.extra)
                );
            }
        }
        assert_eq!(ops.len(), 44);
        for special in ["CDQE", "CQO", "DAA", "DAS"] {
            assert_eq!(
                run(special, 0, 0, false, 0, width, false).is_ok(),
                ops.contains(special)
            );
        }
    }
    assert_eq!(all.len(), 46);
    assert!(run("?", 1, 2, false, 0, 32, false).is_err());
    assert!(run("ADD", 1, 2, false, 0, 16, false).is_err());
}

#[test]
fn arithmetic_and_flags_match_wide_arithmetic() {
    for width in [32, 64] {
        let top = 1u64 << (width - 1);
        let limit = i128::from(top);
        let m = word(width);
        let edge = [
            0,
            1,
            2,
            7,
            8,
            15,
            16,
            31,
            127,
            128,
            255,
            256,
            0x1234_5678,
            top - 1,
            top,
            top + 1,
            m - 1,
            m,
        ];
        for a in edge {
            for b in edge {
                for carry in [false, true] {
                    for op in ["ADD", "ADC", "SUB", "SBB", "CMP", "INC", "DEC", "NEG"] {
                        let step = matches!(op, "INC" | "DEC");
                        let (x, y) = match op {
                            "NEG" => (0, a),
                            "INC" | "DEC" => (a, 1),
                            _ => (a, b),
                        };
                        let d = if matches!(op, "ADD" | "ADC" | "INC") {
                            1
                        } else {
                            -1
                        };
                        let c = if matches!(op, "ADC" | "SBB") && carry {
                            1
                        } else {
                            0
                        };
                        let u = i128::from(x) + d * (i128::from(y) + c);
                        let s = sx(x, width) + d * (sx(y, width) + c);
                        let nibble = i128::from(x & 15) + d * (i128::from(y & 15) + c);
                        let expected = u as u64 & m;
                        let pf = (0..8).filter(|i| expected & (1 << i) != 0).count() % 2 == 0;
                        let flags = [
                            f(if step {
                                carry
                            } else {
                                u < 0 || u > i128::from(m)
                            }),
                            f(pf),
                            f(!(0..16).contains(&nibble)),
                            f(expected == 0),
                            f(expected >= top),
                            f(!(-limit..limit).contains(&s)),
                        ];
                        let got = run(op, a, b, carry, 1, width, false).unwrap();
                        assert_eq!(
                            (got.value, got.flags),
                            (Some(expected), flags),
                            "{op}/{width} {a:X} {b:X} {carry}"
                        );
                    }
                }
            }
        }
        let sample = eval("ADD", 0x63, 1, width);
        assert_eq!((sample.value, sample.flags), (Some(100), [Clear; 6]));
        assert_eq!(
            eval("ADD", top - 1, 1, width).flags,
            [Clear, Set, Set, Clear, Set, Set]
        );
    }
}

#[test]
fn products_division_and_faults() {
    for width in [32, 64] {
        let m = word(width);
        let high = 1u64 << (width - 1);
        for a in [0, 1, 2, 9, high - 1, high, high + 1, m - 1, m] {
            for b in [0, 1, 2, 3, high, high + 1, m - 2, m] {
                for signed in [false, true] {
                    let product = eval(if signed { "IMUL" } else { "MUL" }, a, b, width);
                    let reconstructed = (u128::from(product.extra.unwrap().1) << width)
                        | u128::from(product.value.unwrap());
                    let reference = if signed {
                        (sx(a, width) * sx(b, width)) as u128
                    } else {
                        u128::from(a) * u128::from(b)
                    };
                    assert_eq!(reconstructed, reference & (u128::MAX >> (128 - width * 2)));
                    let overflow = f(if signed {
                        reference as i128 != sx(reference as u64 & m, width)
                    } else {
                        reference > u128::from(m)
                    });
                    assert_eq!(
                        product.flags,
                        [overflow, Undefined, Undefined, Undefined, Undefined, overflow]
                    );
                    let division = run(
                        if signed { "IDIV" } else { "DIV" },
                        a,
                        b,
                        false,
                        1,
                        width,
                        false,
                    );
                    if b == 0 || (signed && a == high && b == m) {
                        assert!(division.is_err());
                        continue;
                    }
                    let division = division.unwrap();
                    let (x, y) = if signed {
                        (sx(a, width), sx(b, width))
                    } else {
                        (i128::from(a), i128::from(b))
                    };
                    assert_eq!(division.value, Some((x / y) as u64 & m));
                    assert_eq!(division.extra, Some(("Remainder", (x % y) as u64 & m)));
                    assert_eq!(division.flags, [Undefined; 6]);
                }
            }
        }
    }
}

#[test]
fn shift_and_rotate_boundaries() {
    for width in [32, 64] {
        let value_mask = word(width);
        let top = 1u64 << (width - 1);
        for a in [
            0,
            1,
            top,
            top | 1,
            value_mask,
            0xcafe_1234_4567_8901 & value_mask,
        ] {
            let source = 0x3aff_1281_9abe_1407 & value_mask;
            for count in 0..=255u32 {
                let n = count % width;
                let b = u64::from(count);
                let pair = (u128::from(a) << width) | u128::from(source);
                let rev_pair = (u128::from(source) << width) | u128::from(a);
                for (op, operand, expected) in [
                    ("SHL", b, (u128::from(a) << n) as u64),
                    ("SHR", b, a >> n),
                    ("SAR", b, (sx(a, width) >> n) as u64),
                    ("SHLD", source, ((pair << n) >> width) as u64),
                    ("SHRD", source, (rev_pair >> n) as u64),
                ] {
                    let r = run(op, a, operand, true, count, width, false).unwrap();
                    assert_eq!(
                        r.value,
                        Some(expected & value_mask),
                        "{op}/{width}: {a:X} count={count}"
                    );
                    if n == 0 {
                        assert_eq!(r.flags, [Set, Kept, Kept, Kept, Kept, Kept]);
                    } else {
                        let bit = if matches!(op, "SHL" | "SHLD") {
                            width - n
                        } else {
                            n - 1
                        };
                        assert_eq!(r.flags[0], f(a & (1 << bit) != 0));
                        assert_eq!(
                            r.flags[5],
                            if n == 1 {
                                f((a ^ expected) & top != 0)
                            } else {
                                Undefined
                            }
                        );
                    }
                }
                for op in ["ROL", "ROR", "RCL", "RCR"] {
                    for carry in [false, true] {
                        // Treat the optional carry as the extra high bit in
                        // a 33- or 65-bit ring, using a single wide rotation.
                        let through = matches!(op, "RCL" | "RCR");
                        let left = matches!(op, "ROL" | "RCL");
                        let length = width + u32::from(through);
                        let x = u128::from(a) | (u128::from(through && carry) << width);
                        let ring = (1u128 << length) - 1;
                        let rotated = (if left {
                            (x << n) | (x >> (length - n))
                        } else {
                            (x >> n) | (x << (length - n))
                        }) & ring;
                        let expected = rotated as u64 & value_mask;
                        let cf = if n == 0 {
                            carry
                        } else if through {
                            rotated >> width != 0
                        } else if left {
                            expected & 1 != 0
                        } else {
                            expected & top != 0
                        };
                        let of = match n {
                            0 => Kept,
                            1 => f((a ^ expected) & top != 0),
                            _ => Undefined,
                        };
                        let r = run(op, a, b, carry, count, width, false).unwrap();
                        assert_eq!(r.value, Some(expected));
                        assert_eq!(r.flags, [f(cf), Kept, Kept, Kept, Kept, of]);
                    }
                }
            }
        }
    }
}

#[test]
fn logic_bits_and_zero_sources() {
    for width in [32, 64] {
        let m = word(width);
        for bit in 0..width {
            let b = 1u64 << bit;
            let idx = u64::from(bit + width);
            for n in ["BSF", "BSR", "TZCNT"] {
                assert_eq!(eval(n, b, 0, width).value, Some(u64::from(bit)));
            }
            assert_eq!(
                eval("LZCNT", b, 0, width).value,
                Some(u64::from(width - bit - 1))
            );
            for (op, value, expected, cf) in [
                ("BT", b, b, Set),
                ("BTS", 0, b, Clear),
                ("BTR", m, m ^ b, Set),
                ("BTC", b, 0, Set),
            ] {
                let got = eval(op, value, idx, width);
                assert_eq!(got.value, Some(expected));
                assert_eq!(
                    got.flags,
                    [cf, Undefined, Undefined, Kept, Undefined, Undefined]
                );
            }
            let x = m << (bit) & m;
            assert_eq!(eval("BLSI", x, 0, width).value, Some(b));
            assert_eq!(eval("BLSR", x, 0, width).value, Some(x - b));
            assert_eq!(
                eval("POPCNT", x, 0, width).value,
                Some(u64::from(width - bit))
            );
            assert_eq!(
                eval("BSWAP", b, 0, width).value,
                Some(1u64 << ((width / 8 - 1 - bit / 8) * 8 + bit % 8))
            );
            assert_eq!(eval("NOT", b, 0, width).value, Some(m ^ b));
            for (op, result) in [("AND", b), ("OR", m), ("XOR", m ^ b), ("TEST", b)] {
                let got = eval(op, m, b, width);
                assert_eq!(got.value, Some(result));
                assert_eq!(got.flags[0], Clear);
                assert_eq!(got.flags[2], Undefined);
                assert_eq!(got.flags[5], Clear);
            }
        }
        for op in ["BSF", "BSR"] {
            let r = eval(op, 0, 0, width);
            assert_eq!(r.value, None);
            assert_eq!(
                r.flags,
                [Undefined, Undefined, Undefined, Set, Undefined, Undefined]
            );
        }
        for op in ["TZCNT", "LZCNT"] {
            let r = eval(op, 0, 0, width);
            assert_eq!(r.value, Some(width as u64));
            assert_eq!(
                r.flags,
                [Set, Undefined, Undefined, Clear, Undefined, Undefined]
            );
        }
        assert_eq!(
            eval("POPCNT", 0, 0, width).flags,
            [Clear, Clear, Clear, Set, Clear, Clear]
        );
    }
}

#[test]
fn sign_extensions_and_known_carry() {
    for width in [32, 64] {
        for carry in [false, true] {
            for (op, a, expected, extra) in [
                ("CBW", 0x12340080, 0x1234ff80, None),
                ("CWDE", 0x12348000, 0xffff8000, None),
                ("CWD", 0x1234f000, 0xffff, Some(("AX", 0xf000))),
                ("CDQ", 0x80000001, 0xffffffff, Some(("EAX", 0x80000001))),
            ] {
                let r = run(op, a, 0, carry, 1, width, false).unwrap();
                assert_eq!((r.value, r.extra), (Some(expected), extra));
                assert_eq!(r.flags, [f(carry), Kept, Kept, Kept, Kept, Kept]);
            }
        }
    }
    assert_eq!(eval("CDQE", 0xffffffff, 0, 64).value, Some(u64::MAX));
    let cqo = eval("CQO", 1u64 << 63, 0, 64);
    assert_eq!(
        (cqo.value, cqo.extra),
        (Some(u64::MAX), Some(("RAX", 1u64 << 63)))
    );
}

#[test]
fn all_packed_decimal_operands() {
    let packed = |n: u16| (n / 10) * 16 + n % 10;
    for x in 0..100u16 {
        for y in 0..100u16 {
            for incoming in [0, 1u16] {
                for add in [true, false] {
                    let a = packed(x);
                    let b = packed(y);
                    let raw = if add {
                        a + b + incoming
                    } else {
                        a.wrapping_sub(b + incoming)
                    };
                    let af = if add {
                        (a & 15) + (b & 15) + incoming > 15
                    } else {
                        (a & 15) < (b & 15) + incoming
                    };
                    let expected = if add {
                        x + y + incoming
                    } else {
                        x + 100 - y - incoming
                    };
                    let cf = if add { expected >= 100 } else { expected < 100 };
                    let result = run(
                        if add { "DAA" } else { "DAS" },
                        0x12340000 | u64::from(raw as u8),
                        0,
                        raw > 255,
                        0,
                        32,
                        af,
                    )
                    .unwrap();
                    let byte = packed(expected % 100);
                    assert_eq!(result.value, Some(0x12340000 | u64::from(byte)));
                    assert_eq!(result.flags[0], f(cf));
                    assert_eq!(
                        result.flags[2],
                        f(if add {
                            x % 10 + y % 10 + incoming >= 10
                        } else {
                            x % 10 < y % 10 + incoming
                        })
                    );
                    assert_eq!(result.flags[3], f(byte == 0));
                    assert_eq!(result.flags[4], f(byte >= 128));
                    assert_eq!(result.flags[5], Undefined);
                }
            }
        }
    }
}

#[test]
fn every_known_and_partial_branch_combination() {
    // Assign each relevant input one of four states, then compare the result
    // with all fully known flag combinations consistent with those states.
    for state in 0..1024usize {
        let get = |n: usize| [Clear, Set, Kept, Undefined][(state >> (n * 2)) & 3];
        let seed = [get(0), get(1), get(2), get(3), get(4)];
        let [c, p, z, s, o] = seed;
        let got = branches([c, p, Undefined, z, s, o]);
        let mut outcomes = [0u8; 16];
        for bits in 0..32 {
            let complete: [bool; 5] = std::array::from_fn(|i| bits & (1 << i) != 0);
            if !seed
                .iter()
                .zip(complete)
                .all(|(&given, v)| given == f(v) || matches!(given, Kept | Undefined))
            {
                continue;
            }
            let [c, p, z, s, o] = complete;
            let values = [
                z,
                !z,
                c,
                !c,
                c || z,
                !c && !z,
                s != o,
                s == o,
                z || s != o,
                !z && s == o,
                o,
                !o,
                s,
                !s,
                p,
                !p,
            ];
            for (seen, value) in outcomes.iter_mut().zip(values) {
                *seen |= if value { 2 } else { 1 };
            }
        }
        let want = outcomes.map(|x| match x {
            1 => Some(false),
            2 => Some(true),
            3 => None,
            _ => unreachable!(),
        });
        assert_eq!(got, want, "branch flags {seed:?}");
    }
}

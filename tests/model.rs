//! Exercise the public calculator and converter commands without a window.
use asm_calculator::arm;
use asm_calculator::model::{id::*, Effect, Model, Outcome, ACTIONS, CODES};
use asm_calculator::x86::{self, Flag::*};
use std::collections::HashSet;

const SAMPLE: u64 = 0x0123_4567_89AB_CDEF;
const SIGN: u64 = 1 << 63;
const MODES: [(u16, u16, bool); 5] = [
    (X86, W32, false),
    (X86, W64, false),
    (ARM, W32, true),
    (ARM, W32, false),
    (ARM, W64, false),
];

fn mode(architecture: u16, width: u16, a32: bool) -> Model {
    let mut m = Model::default();
    m.act(architecture);
    m.act(width);
    if a32 {
        m.act(A32);
    }
    assert_eq!(m.arm, architecture == ARM);
    assert_eq!(m.width, if width == W32 { 32 } else { 64 });
    assert_eq!(m.a32(), a32);
    m
}

fn key(m: &Model, name: &str) -> u16 {
    let index = m
        .groups()
        .iter()
        .flat_map(|row| row.split_whitespace())
        .position(|op| op == name)
        .unwrap_or_else(|| panic!("Missing {name}"));
    OP + index as u16
}

fn select(m: &mut Model, name: &str) {
    m.act(key(m, name));
    assert_eq!(m.op(), name);
}

fn nzcv(m: &mut Model, bits: u8) {
    for n in 0..4 {
        if (m.nzcv ^ bits) & (8 >> n) != 0 {
            m.act(NZCV + n);
        }
    }
    assert_eq!(m.nzcv, bits);
}

fn x86_result(m: &Model) -> x86::Answer {
    let Outcome::X86(result) = m.output() else {
        panic!("{} failed: {:?}", m.op(), m.output());
    };
    result
}

fn arm_result(m: &Model) -> arm::Answer {
    let Outcome::Arm(result) = m.output() else {
        panic!("{} failed: {:?}", m.op(), m.output());
    };
    result
}

fn field(m: &mut Model, index: u16, input: &str) {
    m.edit(FIELD + index, input.to_owned());
    assert_eq!(m.invalid, None, "{index}: {input}");
    assert_eq!(m.field(index as usize), input);
}

fn copy(m: &mut Model, command: u16) -> String {
    let Effect::Copy(text) = m.act(command) else {
        panic!("Copy unavailable for command {command}");
    };
    text
}

fn byte_text(x: u64, width: u32, be: bool) -> String {
    let count = width as usize / 8;
    let mut bytes = x.to_le_bytes()[..count].to_vec();
    if be {
        bytes.reverse();
    }
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn defaults_and_first_transfers() {
    let m = Model::default();
    assert!(!m.arm && !m.converter && !m.be && !m.light && !m.pinned);
    assert!(m.hex && !m.carry && !m.aux);
    assert_eq!(
        (m.width, m.order(), m.op(), m.radix, m.count_value()),
        (64, "LE", "ADD", 8, Some(1))
    );
    assert_eq!(m.inputs, ["7FFFFFFFFFFFFFFF", "1"]);
    assert_eq!(x86_result(&m).value, Some(SIGN));
    assert_eq!(x86_result(&m).flags, [Clear, Set, Set, Clear, Set, Set]);
    assert_eq!(m.word(), SAMPLE);
    for (entry, expected) in [
        (OPEN_A, SIGN - 1),
        (OPEN_B, 1),
        (CONVERT, SIGN),
        (CONV, SAMPLE),
    ] {
        let mut m = Model::default();
        m.act(BE);
        assert_eq!(m.act(entry), Effect::Focus(FIELD));
        assert!(m.converter);
        assert_eq!(m.word(), expected);
        assert_eq!(m.field(6), byte_text(expected, 64, true));
        assert_eq!(m.field(3), format!("{expected:064b}"));
        assert_eq!(m.act(CALC), Effect::Focus(A));
        assert!(!m.converter);
        m.act(CONV);
        assert_eq!(m.word(), expected);
    }
}

#[test]
fn settings_before_first_converter_visit() {
    let mut m = Model::default();
    m.act(W32);
    m.act(BE);
    m.act(THEME);
    m.act(ARM);
    m.act(CLEAR);
    assert!(m.light && m.arm && m.be);
    assert_eq!(m.act(PIN), Effect::Pin);
    assert!(m.pinned);
    assert_eq!(m.act(HELP), Effect::Help);
    let extension = key(&m, "UXTB");
    m.act(X86);
    m.act(ARM);
    m.act(W64);
    m.edit(A, "FF0088CC11223344".into());
    m.act(extension);
    assert_eq!(m.op(), "REV32");
    assert_eq!(m.output().value(), Some(0xCC8800FF44332211));
    m.act(W32);
    m.act(extension);
    assert_eq!(m.op(), "UXTB");
    assert_eq!(m.output().value(), Some(0x44));
    m.act(CONV);
    assert_eq!(m.field(0), "89ABCDEF");
    assert_eq!(m.field(6), "89 AB CD EF");
    m.act(W64);
    assert_eq!(m.word(), SAMPLE);
    m.act(CALC);
    m.act(W32);
    m.act(LE);
    m.act(W64);
    m.act(CONV);
    assert_eq!(m.field(6), "EF CD AB 89 67 45 23 01");
    m.act(PIN);
    m.act(THEME);
    assert!(!m.pinned && !m.light);
}

#[test]
fn width_restoration_and_independent_edits() {
    let mut m = Model::default();
    m.edit(A, "FEDCBA9876543210".into());
    m.edit(B, "8000000000000002".into());
    m.act(W32);
    assert_eq!(m.inputs, ["76543210", "2"]);
    m.act(SWAP);
    m.edit(A, "1234".into());
    m.act(DEC);
    assert_eq!(m.inputs[0], "4660");
    m.act(W64);
    m.act(HEX);
    assert_eq!(m.inputs, ["1234", "FEDCBA9876543210"]);
    m.act(CONV);
    m.act(W32);
    m.act(BE);
    m.act(LE);
    m.choose(BASE, 34);
    m.normalize_field(false);
    m.act(W64);
    assert_eq!(m.word(), SAMPLE);
    m.act(W32);
    field(&mut m, 2, "-1");
    m.act(W64);
    assert_eq!(m.word(), u32::MAX as u64);
    assert_eq!(m.field(2), "4294967295");
    m.act(CALC);
    assert_eq!(m.operand(1), Some(0xFEDCBA9876543210));
    m.act(W32);
    m.act(CLEAR);
    m.act(W64);
    assert_eq!(m.inputs, ["0", "0"]);
    assert_eq!(m.word(), u32::MAX as u64);
}

#[test]
fn input_validation_recovery_and_hidden_fields() {
    for (architecture, width, a32) in MODES {
        let mut m = mode(architecture, width, a32);
        let other = if width == W32 { W64 } else { W32 };
        m.edit(A, String::new());
        assert!(matches!(m.output(), Outcome::Error(_)));
        for cmd in [COPY, EXTRA, TO_A, TO_B, CONVERT, OPEN_A] {
            assert_eq!(m.act(cmd), Effect::None);
        }
        m.act(DEC);
        assert!(m.hex);
        m.act(CONV);
        assert_eq!(m.act(other), Effect::Focus(A));
        assert!(!m.converter);
        m.edit(A, "1".into());
        m.edit(B, "?".into());
        assert_eq!(m.act(other), Effect::Focus(B));
        select(&mut m, if architecture == X86 { "NOT" } else { "MVN" });
        assert!(m.unary());
        assert_eq!(m.output().value(), Some((u64::MAX >> (64 - m.width)) - 1));
        m.edit(B, "2".into());
        m.act(CONV);
        let saved = m.word();
        for (index, bad) in [
            (0, "G"),
            (1, "-1"),
            (2, "--1"),
            (3, "20"),
            (4, "!"),
            (5, "1e"),
            (6, "4"),
            (7, r"\x0"),
        ] {
            m.edit(FIELD + index, bad.into());
            m.normalize_field(false);
            assert_eq!(m.invalid, Some(index as usize));
            for cmd in [ROW_COPY, LAST_COPY, SEND_A, SEND_B, BIT, TRANSFORM] {
                assert_eq!(m.act(cmd), Effect::None);
            }
            m.act(CALC);
            assert_eq!(m.act(other), Effect::Focus(FIELD + index));
            assert!(m.converter);
            if index >= 6 {
                assert_eq!(m.act(BE), Effect::Focus(FIELD + index));
                assert!(!m.be);
            }
            assert_eq!(m.field(index as usize), bad);
            assert_eq!(m.word(), saved);
            m.normalize_field(true);
            assert_eq!(m.invalid, None);
            assert_eq!(m.field(index as usize), m.fmt(index as usize, saved));
        }
        m.edit(FIELD + 3, "20".into());
        field(&mut m, 3, "0b1010");
        assert_eq!(m.word(), 10);
        m.normalize_field(false);
        assert_eq!(
            m.field(3),
            format!("{:0width$b}", 10, width = m.width as usize)
        );
        m.edit(FIELD + 5, "bad".into());
        field(&mut m, 0, "F0");
        assert_eq!(m.word(), 240);
        assert_eq!(m.invalid, None);
    }
}

#[test]
fn converter_actions_and_every_bit() {
    assert_eq!(
        ACTIONS,
        ["SHL", "SHR", "SAR", "ROL", "ROR", "NOT", "BSWAP", "REV bits", "− 1", "+ 1"]
    );
    for (architecture, width, a32) in MODES {
        let mut m = mode(architecture, width, a32);
        m.act(CONV);
        let max = u64::MAX >> (64 - m.width);
        let high = 1u64 << (m.width - 1);
        for be in [false, true] {
            m.act(if be { BE } else { LE });
            assert_eq!(m.act(RESET), Effect::Focus(FIELD));
            for n in 0..m.width {
                m.act(BIT + n as u16);
                let x = 1u64 << n;
                assert_eq!(m.word(), x);
                assert_eq!(m.field(6), byte_text(x, m.width, be));
                assert_eq!(
                    m.field(3),
                    format!("{x:0width$b}", width = m.width as usize)
                );
                m.act(BIT + n as u16);
                assert_eq!(m.word(), 0);
            }
            if m.width == 32 {
                m.act(BIT + 32);
                m.act(LAST_BIT);
                assert_eq!(m.word(), 0);
            }
            for x in [0, 1, high, max, 0x823456789ABCDEF1 & max] {
                let byte_order = byte_text(x, m.width, false).replace(' ', "");
                let binary = format!("{x:0width$b}", width = m.width as usize);
                let reversed: String = binary.chars().rev().collect();
                let expected = [
                    (x << 1) & max,
                    x >> 1,
                    (x >> 1) | (x & high),
                    ((x << 1) & max) | (x >> (m.width - 1)),
                    (x >> 1) | ((x & 1) << (m.width - 1)),
                    max ^ x,
                    u64::from_str_radix(&byte_order, 16).unwrap(),
                    u64::from_str_radix(&reversed, 2).unwrap(),
                    x.wrapping_sub(1) & max,
                    x.wrapping_add(1) & max,
                ];
                for (i, word) in expected.into_iter().enumerate() {
                    field(&mut m, 0, &format!("{x:X}"));
                    m.act(TRANSFORM + i as u16);
                    assert_eq!(m.word(), word, "{} on {x:X}", ACTIONS[i]);
                    assert_eq!(m.field(6), byte_text(word, m.width, be));
                }
            }
        }
    }
}

#[test]
fn converter_edits_base_selector_and_copy() {
    for (architecture, width, a32) in MODES {
        let mut m = mode(architecture, width, a32);
        m.act(CONV);
        for be in [false, true] {
            m.act(if be { BE } else { LE });
            for radix in 2..=36 {
                m.choose(BASE, radix - 2);
                field(&mut m, 4, "10");
                assert_eq!(m.word(), radix as u64);
                assert_eq!(m.field(1), radix.to_string());
            }
            m.choose(BASE, 35);
            assert_eq!(m.radix, 36);
            m.choose(BASE, 6);
            field(&mut m, 5, "-1.5");
            assert_eq!(
                m.word(),
                if width == W32 {
                    0xBFC00000
                } else {
                    0xBFF8000000000000
                }
            );
            field(&mut m, 2, "-1");
            assert_eq!(m.field(0), "F".repeat((m.width / 4) as usize));
            field(&mut m, 1, "123");
            assert_eq!(m.field(4), "173");
            field(&mut m, 3, "0000 0111");
            assert_eq!(m.word(), 7);
            field(&mut m, 7, "AB");
            assert_eq!(m.word(), if be { 0x4142 } else { 0x4241 });
            field(&mut m, 6, "41 42 43 44");
            assert_eq!(m.word(), if be { 0x41424344 } else { 0x44434241 });
            m.normalize_field(false);
            for id in 0..8 {
                assert_eq!(copy(&mut m, ROW_COPY + id), m.field(id as usize));
            }
        }
    }
}

#[test]
fn documentation_workflow_and_result_copy() {
    let mut m = Model::default();
    assert_eq!(copy(&mut m, COPY), "8000000000000000");
    assert_eq!(copy(&mut m, RESULT + 1), "9223372036854775808");
    assert_eq!(copy(&mut m, RESULT + 2), "-9223372036854775808");
    assert_eq!(copy(&mut m, RESULT + 3), format!("{SIGN:064b}"));
    m.act(ARM);
    assert_eq!(
        arm_result(&m),
        arm::Answer {
            value: SIGN,
            nzcv: 9,
            written: 15
        }
    );
    m.act(CONVERT);
    m.act(W32);
    field(&mut m, 0, "41424344");
    assert_eq!(m.field(7), "DCBA");
    m.act(BE);
    assert_eq!(m.field(7), "ABCD");
    m.act(BIT + 5);
    assert_eq!(m.field(7), "ABCd");
    assert_eq!(m.act(SEND_A), Effect::Focus(A));
    assert_eq!(m.inputs[0], "41424364");
    m.edit(A, "63".into());
    m.edit(B, "1".into());
    assert_eq!(arm_result(&m).nzcv, 0);
    assert_eq!(copy(&mut m, EXTRA), r"\x00\x00\x00d");
    m.act(LE);
    assert_eq!(copy(&mut m, EXTRA), r"d\x00\x00\x00");
    m.act(CONVERT);
    m.act(BIT);
    m.act(SEND_A);
    assert_eq!(m.output().value(), Some(102));
    assert!(m.arm && !m.converter);
    m.act(DEC);
    assert_eq!(m.inputs, ["101", "1"]);
    m.act(SWAP);
    assert_eq!(m.inputs, ["1", "101"]);
    m.act(CONV);
    m.act(X86);
    assert!(m.converter);
    assert_eq!(m.act(SEND_B), Effect::Focus(B));
    assert_eq!(m.inputs[1], "101");
    assert_eq!(m.act(TO_A), Effect::Focus(A));
    assert_eq!(m.inputs[0], "102");
    assert_eq!(m.act(TO_B), Effect::Focus(B));
    assert_eq!(m.inputs[1], "203");
}

#[test]
fn architecture_and_width_preserve_eligible_selections() {
    let mut m = Model::default();
    select(&mut m, "SUB");
    m.act(ARM);
    assert_eq!(m.op(), "ADDS");
    m.act(W32);
    assert_eq!(
        arm_result(&m),
        arm::Answer {
            value: 0,
            nzcv: 6,
            written: 15
        }
    );
    m.act(A32);
    assert_eq!(
        arm_result(&m),
        arm::Answer {
            value: 0,
            nzcv: 6,
            written: 15
        }
    );
    m.act(W64);
    assert!(!m.a32());
    assert_eq!(m.output().value(), Some(SIGN));
    m.act(W32);
    assert!(m.a32());
    select(&mut m, "TEQ");
    m.act(A64);
    assert_eq!(m.op(), "ADDS");
    select(&mut m, "UXTB");
    m.act(W64);
    assert_eq!(m.op(), "ADDS");
    select(&mut m, "REV32");
    m.act(X86);
    assert_eq!(m.op(), "SUB");
    assert_eq!(m.output().value(), Some(SIGN - 2));
    select(&mut m, "CDQE");
    m.act(W32);
    assert_eq!(m.op(), "ADD");
    select(&mut m, "DAA");
    m.act(ARM);
    assert_eq!(m.op(), "ADDS");
    m.act(W64);
    m.act(X86);
    assert_eq!(m.op(), "ADD");
}

#[test]
fn every_palette_command_passes_operands_and_flags_to_the_correct_engine() {
    for (architecture, width, a32) in MODES {
        let mut m = mode(architecture, width, a32);
        let a = (1u64 << (m.width - 1)) | 0x17;
        m.edit(A, format!("{a:X}"));
        m.edit(B, "5".into());
        m.edit(COUNT, "10".into());
        let names: Vec<_> = m
            .groups()
            .iter()
            .flat_map(|s| s.split_whitespace())
            .collect();
        assert_eq!(names.len(), 44);
        assert_eq!(names.iter().collect::<HashSet<_>>().len(), 44);
        for (i, name) in names.into_iter().enumerate() {
            m.act(OP + i as u16);
            assert_eq!(m.op(), name);
            assert!(!m.hint(name).is_empty());
            assert!(!m.description().is_empty());
            if m.arm {
                for flags in 0..16 {
                    nzcv(&mut m, flags);
                    let conditions = if name.starts_with("CS") { 14 } else { 1 };
                    for cc in 0..conditions {
                        m.choose(COND, cc);
                        let direct = arm::run(name, a, 5, m.width, a32, flags, cc as u8).unwrap();
                        assert_eq!(arm_result(&m), direct, "{name}");
                        assert_eq!(m.nzcv, flags, "{name} must leave incoming flags alone");
                    }
                }
            } else {
                for flags in 0..4 {
                    let (cf, af) = (flags & 1 != 0, flags & 2 != 0);
                    if cf != m.carry {
                        m.act(CF);
                    }
                    if af != m.aux {
                        m.act(AF);
                    }
                    let direct = x86::run(name, a, 5, cf, 10, m.width, af).unwrap();
                    let got = x86_result(&m);
                    assert_eq!(got.value, direct.value, "{name}");
                    assert_eq!(got.extra, direct.extra, "{name}");
                    assert_eq!(got.flags, direct.flags, "{name}");
                }
            }
        }
    }
}

#[test]
fn conditional_select_uses_input_flags_and_preserves_them() {
    assert_eq!(
        CODES,
        ["EQ", "NE", "CS", "CC", "MI", "PL", "VS", "VC", "HI", "LS", "GE", "LT", "GT", "LE"]
    );
    for width in [W32, W64] {
        let mut m = mode(ARM, width, false);
        let max = u64::MAX >> (64 - m.width);
        m.edit(A, "A".into());
        m.edit(B, "5".into());
        for pattern in 0..16 {
            nzcv(&mut m, pattern);
            let (n, z, c, v) = (
                pattern & 8 != 0,
                pattern & 4 != 0,
                pattern & 2 != 0,
                pattern & 1 != 0,
            );
            let truth = [
                z,
                !z,
                c,
                !c,
                n,
                !n,
                v,
                !v,
                c && !z,
                !c || z,
                n == v,
                n != v,
                !z && n == v,
                z || n != v,
            ];
            for (i, &take) in truth.iter().enumerate() {
                m.choose(COND, i as u32);
                for (op, otherwise) in [
                    ("CSEL", 5),
                    ("CSINC", 6),
                    ("CSINV", max - 5),
                    ("CSNEG", max - 4),
                ] {
                    select(&mut m, op);
                    assert!(m.description().starts_with(CODES[i]));
                    assert_eq!(
                        arm_result(&m),
                        arm::Answer {
                            value: if take { 10 } else { otherwise },
                            nzcv: pattern,
                            written: 0,
                        }
                    );
                }
            }
        }
        m.choose(COND, 14);
        assert_eq!(m.condition, 13);
        m.act(CLEAR);
        assert_eq!(m.nzcv, 0);
    }
}

#[test]
fn flags_errors_and_operation_specific_inputs() {
    let mut m = mode(X86, W32, false);
    m.edit(A, "F".into());
    m.edit(B, "0".into());
    select(&mut m, "ADC");
    m.act(CF);
    assert_eq!(m.output().value(), Some(16));
    assert_eq!(x86_result(&m).flags[2], Set);
    m.act(CF);
    m.act(AF);
    m.edit(A, "0".into());
    select(&mut m, "DAA");
    assert_eq!(m.output().value(), Some(6));
    select(&mut m, "BSF");
    assert_eq!(m.output().value(), None);
    assert_eq!(x86_result(&m).flags[3], Set);
    assert_eq!(m.act(COPY), Effect::None);
    select(&mut m, "DIV");
    assert!(matches!(m.output(), Outcome::Error(_)));
    assert_eq!(m.act(CONVERT), Effect::None);
    m.edit(A, "11".into());
    m.edit(B, "5".into());
    assert_eq!(m.output().extra(), Some(("Remainder", 2)));
    assert_eq!(copy(&mut m, EXTRA), "00000002");
    select(&mut m, "MUL");
    m.edit(A, "FFFFFFFF".into());
    assert_eq!(m.output().extra(), Some(("High 32", 4)));
    select(&mut m, "SHLD");
    m.edit(COUNT, "-1".into());
    assert!(matches!(m.output(), Outcome::Error(_)));
    m.edit(A, "1".into());
    m.edit(COUNT, "10".into());
    assert_eq!(m.output().value(), Some(1024));
    m.act(CLEAR);
    assert_eq!(m.count_value(), Some(1));
    assert!(!m.aux && !m.carry);
    m.edit(A, "1".into());
    select(&mut m, "SUB");
    assert_eq!(x86_result(&m).flags[0], Clear);
    m.act(ARM);
    select(&mut m, "SUBS");
    assert_eq!(arm_result(&m).nzcv, 2);
    select(&mut m, "SDIV");
    assert_eq!(m.output().value(), Some(0));
    m.edit(A, "".into());
    assert!(matches!(m.output(), Outcome::Error(_)));
    m.edit(A, "1".into());
    m.edit(B, "20".into());
    select(&mut m, "LSL");
    assert_eq!(m.output().value(), Some(1));
    m.act(A32);
    assert_eq!(m.output().value(), Some(0));
    m.act(W64);
    assert_eq!(m.output().value(), Some(1u64 << 32));
}

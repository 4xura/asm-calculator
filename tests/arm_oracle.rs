//! Optional independent comparison. Run through check-arm.ps1 with Unicorn and
//! Keystone installed in the selected Python environment.
use asm_calculator::arm::{groups, holds, run, Answer};
use std::collections::BTreeMap;
use std::{env, fs};

const MODES: [(&str, u32, bool); 3] = [("A32", 32, true), ("W32", 32, false), ("X64", 64, false)];
const HEADER: &str = "mode\top\ta\tb\tnzcv\tcond\tresult\tflags\twritten";

fn hex(field: &str) -> u64 {
    u64::from_str_radix(field, 16).expect("invalid hexadecimal reference field")
}

fn nibble(field: &str) -> u8 {
    assert_eq!(field.len(), 1, "expected a single hexadecimal digit");
    hex(field) as u8
}

#[test]
#[ignore = "requires the external ARM reference vectors from check-arm.ps1"]
fn compare_arm_reference() {
    let path = env::var_os("ASM_ARM_VECTORS").expect("set ASM_ARM_VECTORS to the reference TSV");
    let data = fs::read_to_string(path).expect("cannot read ARM reference TSV");
    let mut rows = data.lines();
    assert_eq!(rows.next(), Some(HEADER), "unrecognized ARM reference file");

    // A truncated generator run must fail even if all available results match.
    let mut coverage = BTreeMap::new();
    let mut observations = [0_usize; 3];
    let mut predicates = [0_usize; 3];
    for (mode, width, a32) in MODES {
        let ops = groups(width, a32).iter().flat_map(|g| g.split_whitespace());
        for op in ops.chain(["PRED"]) {
            let conditions = match op {
                "CSEL" | "CSINC" | "CSINV" | "CSNEG" | "PRED" => 14,
                _ => 1,
            };
            for cc in 0..conditions {
                assert!(coverage.insert((mode, op, cc), 0_u16).is_none());
            }
        }
    }

    for (i, row) in rows.enumerate() {
        let line = i + 2;
        let columns: Vec<_> = row.split('\t').collect();
        assert_eq!(columns.len(), 9, "malformed row at line {line}");
        let (mode, op) = (columns[0], columns[1]);
        let (a, b) = (hex(columns[2]), hex(columns[3]));
        let (seed, cc) = (nibble(columns[4]), nibble(columns[5]));
        let expected = Answer {
            value: hex(columns[6]),
            nzcv: nibble(columns[7]),
            written: nibble(columns[8]),
        };
        let seen = coverage
            .get_mut(&(mode, op, cc))
            .unwrap_or_else(|| panic!("unexpected case on line {line}: {row}"));
        *seen |= 1_u16 << seed;
        let index = MODES.iter().position(|m| m.0 == mode).unwrap();
        let (_, width, a32) = MODES[index];
        let got = if op == "PRED" {
            predicates[index] += 1;
            Answer {
                value: u64::from(holds(cc, seed)),
                nzcv: seed,
                written: 0,
            }
        } else {
            observations[index] += 1;
            run(op, a, b, width, a32, seed, cc)
                .unwrap_or_else(|e| panic!("line {line}: {row}: {e}"))
        };
        assert_eq!(got, expected, "line {line}: {row}");
    }
    for (key, seen) in coverage {
        assert_eq!(
            seen,
            u16::MAX,
            "incomplete incoming NZCV coverage for {key:?}"
        );
    }
    assert_eq!(
        observations,
        [83_720, 90_102, 96_758],
        "missing instruction vectors"
    );
    assert_eq!(predicates, [224; 3], "missing branch vectors");
    for (i, (mode, _, _)) in MODES.iter().enumerate() {
        println!(
            "{mode}: {} result/NZCV cases, {} branch checks",
            observations[i], predicates[i]
        );
    }
    println!(
        "{} ARM instruction cases, {} conditions, all 16 incoming flag states, 0 discrepancies.",
        observations.iter().sum::<usize>(),
        predicates.iter().sum::<usize>()
    );
}

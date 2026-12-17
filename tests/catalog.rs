//! Check that the compact metadata preserves every visible operation and
//! correctly distinguishes one-input and two-input instructions.
use asm_calculator::{arm, x86};
use std::collections::BTreeSet;

#[test]
fn instruction_metadata_covers_both_palettes() {
    let mut seen_x86 = BTreeSet::new();
    let mut seen_arm = BTreeSet::new();
    let unary_x86 = "INC DEC NEG NOT BSWAP BSF BSR LZCNT TZCNT BLSI BLSR POPCNT CBW CWDE CWD CDQ CDQE CQO DAA DAS";
    let unary_arm = "NEG NEGS NGC NGCS MVN CLZ CLS RBIT REV REV16 REV32 REVSH SXTB SXTH UXTB";
    for width in [32, 64] {
        for op in x86::groups(width).iter().flat_map(|s| s.split(' ')) {
            assert!(!x86::hint(op).is_empty(), "{op}");
            assert_eq!(
                x86::unary(op),
                unary_x86.split(' ').any(|s| s == op),
                "{op}"
            );
            seen_x86.insert(op);
        }
        for a32 in [false, true] {
            for op in arm::groups(width, a32).iter().flat_map(|s| s.split(' ')) {
                assert_ne!(arm::hint(op), "Unknown ARM instruction", "{op}");
                assert_eq!(
                    arm::unary(op),
                    unary_arm.split(' ').any(|s| s == op),
                    "{op}"
                );
                seen_arm.insert(op);
            }
        }
    }
    assert_eq!((seen_x86.len(), seen_arm.len()), (46, 58));
    for bad in [
        "",
        "UNLISTED",
        "ADC\0",
        "ADC\0\0\0",
        "INC\0",
        "ÉÉÉÉ",
        "CLZ   ",
    ] {
        assert!(x86::hint(bad).is_empty());
        assert_eq!(arm::hint(bad), "Unknown ARM instruction");
    }
}

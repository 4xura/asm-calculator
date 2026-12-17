//! Independent binary32/binary64 checks against the Windows Universal CRT.
#![cfg(windows)]

use asm_calculator::values::{format, parse};
use std::ffi::{c_char, CString};
use std::ptr;

#[link(name = "ucrtbase", kind = "raw-dylib")]
extern "C" {
    fn strtof(s: *const c_char, end: *mut *mut c_char) -> f32;
    fn strtod(s: *const c_char, end: *mut *mut c_char) -> f64;
}

fn reference(text: &str, width: u32) -> u64 {
    let input = CString::new(text).unwrap();
    let mut end = ptr::null_mut();
    // The input is a live NUL-terminated string and the CRT writes the end pointer.
    let result = unsafe {
        if width == 32 {
            u64::from(strtof(input.as_ptr(), &mut end).to_bits())
        } else {
            strtod(input.as_ptr(), &mut end).to_bits()
        }
    };
    assert_eq!(
        end.cast_const(),
        input.as_ptr().wrapping_add(text.len()),
        "partial parse of {text}"
    );
    result
}

#[test]
fn windows_ucrt_floating_point() {
    let mut state = 77572u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for width in [32, 64] {
        let (infinity, range) = if width == 32 {
            (0x7f80_0000u64, 55i32)
        } else {
            (0x7ff0_0000_0000_0000u64, 340i32)
        };
        let sign = 1u64 << (width - 1);
        let mask = sign | (sign - 1);
        let edges = [
            0,
            1,
            sign,
            sign + 1,
            infinity,
            infinity | sign,
            infinity - 1,
            sign | (infinity - 1),
            infinity + 1,
            sign | (infinity + 1),
        ];
        let mut nan = 0;
        for i in 0..40_000 {
            let bits = edges.get(i).copied().unwrap_or_else(|| next() & mask);
            let display = format(5, bits, 8, width, false);
            if bits & !sign > infinity {
                nan += 1;
                assert_eq!(display, "NaN");
            } else {
                assert_eq!(reference(&display, width), bits, "{width}: {display}");
            }
            let prefix = if next() & 1 == 0 { "" } else { "-" };
            let first = 1 + next() % 9;
            let a = next() % 10_000_000_000;
            let b = next() % 10_000_000_000;
            let exponent = (next() % (2 * range) as u64) as i32 - range;
            let input = format!("{prefix}{first}.{a:010}{b:010}e{exponent}");
            let raw = reference(&input, width);
            // The converter rejects decimal overflow, whereas the CRT returns infinity.
            let expected = (raw & !sign != infinity).then_some(raw);
            assert_eq!(
                parse(5, &input, 8, width, false),
                expected,
                "{width}: {input}"
            );
        }
        println!(
            "{width}-bit: {} non-NaN renders, {nan} NaN classifications, 40000 decimal inputs",
            40_000 - nan
        );
    }
}

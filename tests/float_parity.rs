//! Compare the Windows C runtime implementation against the Rust desktop backend.
use asm_calculator::values::{format, parse};
use std::fmt::Write;
fn float_bits(input: &str, width: u32) -> Option<u64> {
    let s = input.trim();
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    let sign = u64::from(s.starts_with('-')) << (width - 1);
    if body.eq_ignore_ascii_case("inf") || body.eq_ignore_ascii_case("infinity") {
        return Some(
            sign | if width == 32 {
                0x7f80_0000
            } else {
                0x7ff0_0000_0000_0000
            },
        );
    }
    if body.eq_ignore_ascii_case("nan") {
        return Some(
            sign | if width == 32 {
                0x7fc0_0000
            } else {
                0x7ff8_0000_0000_0000
            },
        );
    }
    if body.len() > 1100 {
        return None;
    }
    if let Some((_, exp)) = body.split_once(['e', 'E']) {
        if exp.strip_prefix(['+', '-']).unwrap_or(exp).len() > 4 {
            return None;
        }
    }
    // Parse directly at the requested precision to avoid double rounding for f32.
    // A numeric overflow is a field error, distinct from explicitly typing Infinity.
    if width == 32 {
        let value = s.parse::<f32>().ok()?;
        value.is_finite().then(|| u64::from(value.to_bits()))
    } else {
        let value = s.parse::<f64>().ok()?;
        value.is_finite().then(|| value.to_bits())
    }
}

fn float_text(bits: u64, width: u32) -> String {
    let value = if width == 32 {
        f64::from(f32::from_bits(bits as u32))
    } else {
        f64::from_bits(bits)
    };
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value.is_sign_negative() {
            "-Infinity"
        } else {
            "Infinity"
        }
        .into();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.into();
    }
    // Match the desktop converter's general format. Try 7 or 15 significant
    // digits first, then use 9 or 17 if the shorter text changes any bits.
    let mut places: usize = if width == 32 { 6 } else { 14 };
    let mut text = format!("{value:.places$E}");
    if float_bits(&text, width) != Some(bits) {
        places += 2;
        text.clear();
        write!(text, "{value:.places$E}").unwrap();
    }
    let (mantissa, exponent) = text.split_once('E').unwrap();
    let exponent: i32 = exponent.parse().unwrap();
    if exponent < -4 || exponent > places as i32 {
        let len = mantissa.trim_end_matches('0').trim_end_matches('.').len();
        text.truncate(len);
        write!(text, "E{exponent:+03}").unwrap();
    } else {
        let decimals = (places as i32 - exponent) as usize;
        text.clear();
        write!(text, "{value:.decimals$}").unwrap();
        if decimals > 0 {
            text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
        }
    }
    text
}

#[test]
fn exact_equivalence() {
    let mut state = 77572u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut mismatched_text = 0;
    let mut mismatched_input = 0;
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
        for i in 0..200_000 {
            let bits = edges.get(i).copied().unwrap_or_else(|| next() & mask);
            let display = format(5, bits, 8, width, false);
            let old = float_text(bits, width);
            if display != old {
                mismatched_text += 1;
                if mismatched_text <= 10 {
                    eprintln!("output mismatch: {width} {bits:X} {display} != {old}");
                }
            }
            if bits & !sign <= infinity {
                assert_eq!(float_bits(&display, width), Some(bits));
            }
            let prefix = if next() & 1 == 0 { "" } else { "-" };
            let first = 1 + next() % 9;
            let a = next() % 10_000_000_000;
            let b = next() % 10_000_000_000;
            let exponent = (next() % (2 * range) as u64) as i32 - range;
            let input = format!("{prefix}{first}.{a:010}{b:010}e{exponent}");
            if parse(5, &input, 8, width, false) != float_bits(&input, width) {
                mismatched_input += 1;
                if mismatched_input <= 10 {
                    eprintln!("input mismatch: {width} {input}");
                }
            }
        }
    }
    println!("{mismatched_text} output and {mismatched_input} input mismatches");
    assert_eq!(mismatched_text + mismatched_input, 0);
}

#[test]
fn decimal_display_ties_to_even() {
    // Both binary numbers are exactly representable halfway between decimal
    // digits. These catch a missing standard-rounding CRT startup initializer.
    let a = u64::from((1.0f32 + 1.0 / 512.0).to_bits());
    let b = (1.0f64 + 1.0 / 131072.0).to_bits();
    assert_eq!(format(5, a, 8, 32, false), "1.00195312");
    assert_eq!(format(5, a | 1 << 31, 8, 32, false), "-1.00195312");
    assert_eq!(format(5, b, 8, 64, false), "1.0000076293945312");
    assert_eq!(format(5, b | 1 << 63, 8, 64, false), "-1.0000076293945312");
}

#[test]
fn reject_non_decimal_crt_extensions() {
    for width in [32, 64] {
        for s in [
            "", " ", ".", "0x1p0", "0X1.0", "1d2", "3\0", "+1.", "1e", "-.", "e", "NaN(1)",
            "1.#INF", "1e00001", "Infinity", "-0", "2.5",
        ] {
            assert_eq!(parse(5, s, 8, width, false), float_bits(s, width), "{s:?}");
        }
    }
}

//! The calculator and converter share one fixed-width integer bit pattern.
//! Byte order applies only to the byte and ASCII fields.
#[cfg(all(windows, target_env = "msvc"))]
use crate::decimal;
use crate::{mask, signed};
#[cfg(not(all(windows, target_env = "msvc")))]
use alloc::format;
use alloc::{
    borrow::{Cow, ToOwned},
    string::{String, ToString},
};
#[cfg(not(all(windows, target_env = "msvc")))]
use core::fmt::Write;

const DIGITS: &[u8; 36] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

pub fn guidance(id: usize, width: u32, be: bool) -> String {
    let first = if be {
        "most significant byte first"
    } else {
        "least significant byte first"
    };
    match id {
        0 => [
            "Enter up to ",
            &(width / 4).to_string(),
            " hexadecimal digits. The 0x prefix is optional.",
        ]
        .concat(),
        1 => ["Enter an integer from 0 to ", &mask(width).to_string(), "."].concat(),
        2 => {
            let high = 1u64 << (width - 1);
            [
                "Enter an integer from -",
                &high.to_string(),
                " to ",
                &(high - 1).to_string(),
                ".",
            ]
            .concat()
        }
        3 => [
            "Enter up to ",
            &width.to_string(),
            " binary digits. Spaces and underscores are allowed.",
        ]
        .concat(),
        4 => [
            "Enter an unsigned ",
            &width.to_string(),
            "-bit value in the selected base.",
        ]
        .concat(),
        5 => [
            "Enter a binary",
            &width.to_string(),
            " value in decimal, or use Infinity, -Infinity or NaN.",
        ]
        .concat(),
        6 => [
            "Enter 1 to ",
            &(width / 8).to_string(),
            " hex byte pairs, ",
            first,
            ".",
        ]
        .concat(),
        7 => [
            "Enter up to ",
            &(width / 8).to_string(),
            " ASCII bytes, ",
            first,
            r". Use \\ or \xNN.",
        ]
        .concat(),
        _ => String::new(),
    }
}

fn clean(s: &str) -> Cow<'_, str> {
    let s = s.trim();
    let separator = |c: char| matches!(c, ' ' | '_' | '\r' | '\n' | '\t');
    if s.contains(separator) {
        Cow::Owned(s.chars().filter(|&c| !separator(c)).collect())
    } else {
        Cow::Borrowed(s)
    }
}

/// Positive operands may use the full unsigned range. Negative operands must
/// fit the signed range and are returned in two's-complement form.
pub fn integer(s: &str, radix: u32, allow_minus: bool, width: u32) -> Option<u64> {
    if !(2..=36).contains(&radix) || !matches!(width, 32 | 64) {
        return None;
    }
    let s = clean(s);
    let negative = s.starts_with('-');
    if negative && !allow_minus {
        return None;
    }
    let mut digits = s.strip_prefix(['+', '-']).unwrap_or(&s);
    match (radix, digits.as_bytes()) {
        (16, [b'0', b'x' | b'X', ..]) | (2, [b'0', b'b' | b'B', ..]) => digits = &digits[2..],
        _ => {}
    }
    // from_str_radix accepts a leading plus, but the sign slot was already consumed.
    if digits.starts_with('+') {
        return None;
    }
    let magnitude = u64::from_str_radix(digits, radix).ok()?;
    if negative {
        (magnitude <= 1u64 << (width - 1)).then(|| magnitude.wrapping_neg() & mask(width))
    } else {
        (magnitude <= mask(width)).then_some(magnitude)
    }
}

pub(crate) fn base_text(mut x: u64, radix: u32, digits: usize) -> String {
    if !(2..=36).contains(&radix) {
        return String::new();
    }
    let base = u64::from(radix);
    let mut buf = [0u8; 64];
    let mut pos = buf.len();
    loop {
        pos -= 1;
        buf[pos] = DIGITS[(x % base) as usize];
        x /= base;
        if x == 0 {
            break;
        }
    }
    // The fixed-width views use the same encoder as the custom-base row.
    let begin = pos.min(buf.len().saturating_sub(digits));
    buf[begin..pos].fill(b'0');
    core::str::from_utf8(&buf[begin..]).unwrap().to_owned()
}

fn byte_input(input: &str, ascii: bool, width: u32, be: bool) -> Option<u64> {
    let s = if ascii {
        Cow::Borrowed(input)
    } else {
        clean(input)
    };
    if !s.is_ascii() || (!ascii && s.is_empty()) {
        return None;
    }
    let mut rest = s.as_bytes();
    let mut word = 0u64;
    let mut shift = 0;
    while !rest.is_empty() {
        if shift >= width {
            return None;
        }
        let byte = if !ascii || rest.starts_with(br"\x") {
            if ascii {
                rest = &rest[2..];
            }
            let [h, l, more @ ..] = rest else { return None };
            rest = more;
            (char::from(*h).to_digit(16)? << 4 | char::from(*l).to_digit(16)?) as u8
        } else if let Some(more) = rest.strip_prefix(br"\\") {
            rest = more;
            b'\\'
        } else {
            let (&b, more) = rest.split_first()?;
            if b == b'\\' {
                return None;
            }
            rest = more;
            b
        };
        // Short input is zero-extended at the high end in either byte order.
        word = if be {
            (word << 8) | u64::from(byte)
        } else {
            word | (u64::from(byte) << shift)
        };
        shift += 8;
    }
    Some(word)
}

fn byte_text(x: u64, ascii: bool, width: u32, be: bool) -> String {
    let mut output = String::with_capacity((width / 2) as usize);
    let mut bytes = x.to_le_bytes();
    let bytes = &mut bytes[..(width / 8) as usize];
    if be {
        bytes.reverse();
    }
    for &b in bytes.iter() {
        if ascii && (b' '..=b'~').contains(&b) {
            if b == b'\\' {
                output.push('\\');
            }
            output.push(char::from(b));
            continue;
        }
        if ascii {
            output.push_str(r"\x");
        } else if !output.is_empty() {
            output.push(' ');
        }
        output.push(char::from(DIGITS[(b >> 4) as usize]));
        output.push(char::from(DIGITS[(b & 15) as usize]));
    }
    output
}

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
    #[cfg(all(windows, target_env = "msvc"))]
    return decimal::parse(s, width);

    #[cfg(not(all(windows, target_env = "msvc")))]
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
    #[cfg(all(windows, target_env = "msvc"))]
    return decimal::format(value, bits, width);
    #[cfg(not(all(windows, target_env = "msvc")))]
    format_finite(value, bits, width)
}

#[cfg(not(all(windows, target_env = "msvc")))]
fn format_finite(value: f64, bits: u64, width: u32) -> String {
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

pub fn format(id: usize, x: u64, radix: u32, width: u32, be: bool) -> String {
    let x = x & mask(width);
    match id {
        0 => base_text(x, 16, (width / 4) as usize),
        1 => x.to_string(),
        2 => signed(x, width).to_string(),
        3 => base_text(x, 2, width as usize),
        4 => base_text(x, radix, 1),
        5 => float_text(x, width),
        6 | 7 => byte_text(x, id == 7, width, be),
        _ => String::new(),
    }
}

pub fn parse(id: usize, s: &str, radix: u32, width: u32, be: bool) -> Option<u64> {
    if !matches!(width, 32 | 64) {
        return None;
    }
    match id {
        0 => integer(s, 16, false, width),
        1 => integer(s, 10, false, width),
        2 => {
            let value = clean(s).parse::<i64>().ok()?;
            (width == 64 || i32::try_from(value).is_ok()).then(|| value as u64 & mask(width))
        }
        3 => integer(s, 2, false, width),
        4 => integer(s, radix, false, width),
        5 => float_bits(s, width),
        6 | 7 => byte_input(s, id == 7, width, be),
        _ => None,
    }
}

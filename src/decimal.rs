//! Use the system UCRT's C numeric locale without changing application state.
use alloc::{borrow::ToOwned, ffi::CString, string::String};
use core::ffi::{c_char, c_void, CStr};

#[link(name = "ucrt")]
extern "C" {
    fn _create_locale(category: i32, name: *const c_char) -> *mut c_void;
    fn _free_locale(locale: *mut c_void);
    fn _strtof_l(s: *const c_char, end: *mut *mut c_char, locale: *mut c_void) -> f32;
    fn _strtod_l(s: *const c_char, end: *mut *mut c_char, locale: *mut c_void) -> f64;
}
#[link(
    name = "legacy_stdio_definitions",
    kind = "static",
    modifiers = "-bundle"
)]
extern "C" {
    fn _snprintf_l(
        dst: *mut c_char,
        size: usize,
        fmt: *const c_char,
        locale: *mut c_void,
        ...
    ) -> i32;
}

struct Numeric(*mut c_void);
impl Drop for Numeric {
    fn drop(&mut self) {
        unsafe { _free_locale(self.0) }
    }
}

impl Numeric {
    fn new() -> Self {
        const LC_NUMERIC: i32 = 4;
        let ptr = unsafe { _create_locale(LC_NUMERIC, c"C".as_ptr()) };
        assert!(!ptr.is_null());
        Self(ptr)
    }

    fn parse(&self, s: &CStr, width: u32) -> Option<u64> {
        let mut end = core::ptr::null_mut();
        // Direct f32 conversion matters for values close to a rounding boundary.
        let x = unsafe {
            if width == 32 {
                let v = _strtof_l(s.as_ptr(), &mut end, self.0);
                v.is_finite().then(|| u64::from(v.to_bits()))
            } else {
                let v = _strtod_l(s.as_ptr(), &mut end, self.0);
                v.is_finite().then(|| v.to_bits())
            }
        };
        if end.cast_const() == s.as_ptr().wrapping_add(s.count_bytes()) {
            x
        } else {
            None
        }
    }
}

pub fn parse(s: &str, width: u32) -> Option<u64> {
    // The CRT also recognizes hexadecimal floats and implementation-specific tokens.
    if s.is_empty()
        || !s
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'e' | b'E' | b'+' | b'-' | b'.'))
    {
        return None;
    }
    Numeric::new().parse(&CString::new(s).ok()?, width)
}

// Before Windows 10 2004, printf rounded exact decimal ties away from
// zero. Normalize only those ties, keeping the same text as Rust's prior
// ties-to-even formatter. No decimal-to-binary conversion is used to decide.
fn even_tie(buf: &mut [u8; 32], len: usize, value: f64, digits: usize) {
    let end = buf[..len].iter().position(|&b| b == b'E').unwrap_or(len);
    if end == 0 || buf[end - 1] & 1 == 0 {
        return;
    }

    // %G drops trailing zeros, so a shorter mantissa already ends in an
    // implicit even digit. Count only significant digits in the mantissa.
    let mut significant = 0;
    let mut decimal = None;
    for (i, &b) in buf[..end].iter().enumerate() {
        if b == b'.' {
            decimal = Some(i);
        } else if b.is_ascii_digit() && (b != b'0' || significant != 0) {
            significant += 1;
        }
    }
    if significant != digits {
        return;
    }

    let fractional = decimal.map_or(0, |point| end - point - 1);
    let mut power = -(fractional as i32);
    if end < len {
        let mut exp = 0;
        for &b in &buf[end + 2..len] {
            exp = 10 * exp + i32::from(b - b'0');
        }
        power += if buf[end + 1] == b'-' { -exp } else { exp };
    }
    // The last printed place has value 10^power. For a halfway value,
    // 2*abs(value)/10^power must be an odd integer. Strip powers of two
    // and check any remaining factors of five in the denominator.
    let bits = value.to_bits();
    let exp = ((bits >> 52) & 2047) as i32;
    if exp == 0 {
        return;
    } // Subnormals cannot tie at 17 or fewer digits.
    let mantissa = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
    let zeros = mantissa.trailing_zeros();
    if exp - 1023 - 52 + zeros as i32 + 1 != power {
        return;
    }
    let mut odd = mantissa >> zeros;
    for _ in 0..power {
        if !odd.is_multiple_of(5) {
            return;
        }
        odd /= 5;
    }

    // A halfway result with an odd last digit rounded upward. Decrement it
    // and remove any newly insignificant zeros from the fractional part.
    buf[end - 1] -= 1;
    if let Some(point) = decimal {
        let mut dest = end;
        while dest > point + 1 && buf[dest - 1] == b'0' {
            dest -= 1;
        }
        if dest == point + 1 {
            dest = point;
        }
        buf.copy_within(end..=len, dest);
    }
}

pub fn format(value: f64, bits: u64, width: u32) -> String {
    let locale = Numeric::new();
    let (short, full) = if width == 32 {
        (c"%.7G", c"%.9G")
    } else {
        (c"%.15G", c"%.17G")
    };
    let render = |spec: &CStr, digits: usize| {
        let mut buf = [0u8; 32];
        // Each fixed format reads exactly one C double.
        let n = unsafe {
            _snprintf_l(
                buf.as_mut_ptr().cast(),
                buf.len(),
                spec.as_ptr(),
                locale.0,
                value,
            )
        };
        assert!((n as usize) < buf.len());
        even_tie(&mut buf, n as usize, value, digits);
        buf
    };
    let digits = if width == 32 { 7 } else { 15 };
    let mut buf = render(short, digits);
    if locale.parse(CStr::from_bytes_until_nul(&buf).unwrap(), width) != Some(bits) {
        buf = render(full, digits + 2);
    }
    CStr::from_bytes_until_nul(&buf)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned()
}

use asm_calculator::values::{format, guidance, integer, parse};

fn limit(width: u32) -> u64 {
    u64::MAX >> (64 - width)
}

fn words(width: u32) -> impl Iterator<Item = u64> {
    let max = limit(width);
    let top = (max >> 1) + 1;
    let edges = [
        0,
        1,
        2,
        15,
        16,
        255,
        256,
        top - 1,
        top,
        top + 1,
        max - 1,
        max,
    ];
    let mut state = 7473u64;
    edges.into_iter().chain((0..1024).map(move |_| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state & max
    }))
}

#[test]
fn all_bases_and_widths() {
    for width in [32, 64] {
        for x in words(width) {
            for base in 2..=36 {
                let digits = format(4, x, base, width, false);
                assert_eq!(u64::from_str_radix(&digits, base), Ok(x));
                assert!(!digits.starts_with('0') || digits == "0");
                assert_eq!(digits, digits.to_ascii_uppercase());
                assert_eq!(digits, format(4, x, base, width, true));
                assert_eq!(parse(4, &digits, base, width, true), Some(x));
                assert_eq!(
                    parse(4, &digits.to_ascii_lowercase(), base, width, false),
                    Some(x)
                );
            }
        }
        for base in [0, 1, 37, u32::MAX] {
            assert_eq!(parse(4, "1", base, width, false), None);
        }
        assert_eq!(parse(4, "Z", 36, width, false), Some(35));
        assert_eq!(parse(4, "Z", 35, width, false), None);
    }
}

#[test]
fn widths_endianness_and_signed_domains() {
    for width in [32, 64] {
        let max = limit(width);
        let top = (max >> 1) + 1;
        let overflow = (u128::from(max) + 1).to_string();
        for be in [false, true] {
            let read = |id, text: &str| parse(id, text, 8, width, be);
            assert_eq!(read(1, &max.to_string()), Some(max));
            assert_eq!(read(1, &overflow), None);
            assert_eq!(read(1, "-1"), None);
            assert_eq!(read(2, "-1"), Some(max));
            assert_eq!(read(2, &format!("-{top}")), Some(top));
            assert_eq!(read(2, &format!("-{}", top + 1)), None);
            assert_eq!(read(2, &format!("+{}", top - 1)), Some(top - 1));
            assert_eq!(read(2, &top.to_string()), None);
            assert_eq!(
                read(0, &format!("1{}", "0".repeat((width / 4) as usize))),
                None
            );
            assert_eq!(read(3, &format!("1{}", "0".repeat(width as usize))), None);
            assert_eq!(
                format(0, u64::MAX, 8, width, be),
                "F".repeat((width / 4) as usize)
            );
            assert_eq!(format(2, u64::MAX, 8, width, be), "-1");
            for x in words(width) {
                let hex = format(0, x, 8, width, be);
                let binary = format(3, x, 8, width, be);
                assert_eq!(hex.len(), (width / 4) as usize);
                assert_eq!(binary.len(), width as usize);
                assert_eq!(u64::from_str_radix(&hex, 16), Ok(x));
                assert_eq!(u64::from_str_radix(&binary, 2), Ok(x));
                let signed = if width == 32 {
                    i64::from(x as i32)
                } else {
                    x as i64
                };
                assert_eq!(format(2, x, 8, width, be), signed.to_string());
                for id in [0, 1, 2, 3, 5] {
                    let text = format(id, x, 8, width, be);
                    assert_eq!(text, format(id, x, 8, width, !be));
                    if text != "NaN" {
                        assert_eq!(read(id, &text), Some(x), "id {id}, width {width}: {text}");
                    }
                }
            }
        }
    }
}

#[test]
fn operands_accept_one_sign_and_the_selected_prefix() {
    for width in [32, 64] {
        let max = limit(width);
        let top = (max >> 1) + 1;
        let read = |s: &str, r| integer(s, r, true, width);
        assert_eq!(read("  0x00_6\t4\r\n", 16), Some(100));
        assert_eq!(read("0B0110 0100", 2), Some(100));
        assert_eq!(read("+0x0064", 16), Some(100));
        assert_eq!(read("0B01", 16), Some(0xB01));
        assert_eq!(read("-0X1", 16), Some(max));
        assert_eq!(read("-0b10", 2), Some(max - 1));
        assert_eq!(read("-0", 10), Some(0));
        assert_eq!(read(&max.to_string(), 10), Some(max));
        assert_eq!(read(&format!("-0x{top:X}"), 16), Some(top));
        assert_eq!(read(&format!("-0x{:X}", top + 1), 16), None);
        assert_eq!(integer("-0", 10, false, width), None);
        for s in [
            "", " ", "+", "-", "_", "0x", "0X_", "++1", "0x+1", "+0x-1", "-+1", "--1", "0xG",
            "3.5", "١", "💡",
        ] {
            assert_eq!(read(s, 16), None, "{s:?}");
        }
        assert_eq!(read("0x11", 10), None);
        assert_eq!(read("0b12", 2), None);
    }
}

#[test]
fn byte_and_ascii_views() {
    for width in [32, 64] {
        let count = (width / 8) as usize;
        for be in [false, true] {
            for x in (0u64..=255).chain(words(width)) {
                let array = if be { x.to_be_bytes() } else { x.to_le_bytes() };
                let bytes = if be {
                    &array[8 - count..]
                } else {
                    &array[..count]
                };
                let hex = bytes
                    .iter()
                    .map(|b| format!("{b:02X}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                let mut ascii = String::new();
                for &b in bytes {
                    match b {
                        b'\\' => ascii.push_str(r"\\"),
                        32..=126 => ascii.push(char::from(b)),
                        _ => ascii.push_str(&format!(r"\x{b:02X}")),
                    }
                }
                assert_eq!(format(6, x, 8, width, be), hex);
                assert_eq!(format(7, x, 8, width, be), ascii);
                assert_eq!(parse(6, &hex, 8, width, be), Some(x));
                assert_eq!(parse(7, &ascii, 8, width, be), Some(x));
            }
            let ascii = |s: &str| parse(7, s, 8, width, be);
            let bytes = |s: &str| parse(6, s, 8, width, be);
            let ab = if be { 0x4142 } else { 0x4241 };
            assert_eq!(ascii("AB"), Some(ab));
            assert_eq!(bytes("41_42"), Some(ab));
            assert_eq!(ascii(r"A\x00B"), Some(if be { 0x410042 } else { 0x420041 }));
            assert_eq!(ascii(r"\x5c"), Some(92));
            assert_eq!(ascii(r"\\"), Some(92));
            assert_eq!(ascii(" "), Some(32));
            assert_eq!(ascii(""), Some(0));
            assert_eq!(bytes("FF"), Some(255));
            assert_eq!(bytes(&"00".repeat(count + 1)), None);
            assert_eq!(ascii(&"A".repeat(count + 1)), None);
            for bad in ["", "0xFF", "-1", "+1", "0", "012", "AA +1", "zz", "🤖"] {
                assert_eq!(bytes(bad), None);
            }
            for bad in [
                r"\", r"\q", r"\x", r"\x1", r"\xGG", r"\x+1", r"\X10", "é", "λ",
            ] {
                assert_eq!(ascii(bad), None);
            }
        }
    }
    assert_eq!(format(7, 0x41424344, 8, 32, false), "DCBA");
    assert_eq!(format(7, 0x41424344, 8, 32, true), "ABCD");
    assert_eq!(format(7, 0x41424364, 8, 32, true), "ABCd");
}

#[test]
fn ieee_special_values_and_syntax() {
    for width in [32, 64] {
        let high = 1u64 << (width - 1);
        let (inf, quiet) = if width == 32 {
            (0x7F80_0000, 0x7FC0_0000)
        } else {
            (0x7FF0_0000_0000_0000, 0x7FF8_0000_0000_0000)
        };
        let read = |s: &str| parse(5, s, 8, width, false);
        let show = |x| format(5, x, 8, width, false);
        assert_eq!(read("-0.00"), Some(high));
        assert_eq!(read("-1e-9999"), Some(high));
        assert_eq!(read("+1e-9999"), Some(0));
        assert_eq!(show(high), "-0");
        assert_eq!(show(0), "0");
        assert_eq!(read("  +Infinity "), Some(inf));
        assert_eq!(read("-inF"), Some(high | inf));
        assert_eq!(read("+nan"), Some(quiet));
        assert_eq!(read("-NaN"), Some(high | quiet));
        assert_eq!(show(inf), "Infinity");
        assert_eq!(show(high | inf), "-Infinity");
        assert_eq!(show(high | inf | 1), "NaN");
        assert_eq!(show(quiet | 17), "NaN");
        assert_eq!(read(".125"), read("125.e-3"));
        assert_eq!(read("1."), read("+.1e1"));
        for bad in [
            "", ".", "e1", "1e+", "1.1.1", "1E00000", "1.E-1E2", "1_0", "1,5", "0xff", "1 2",
            "NaN(1)", "++Inf", "1e9999", "-1e9999",
        ] {
            assert_eq!(read(bad), None, "{bad:?}");
        }
        let smallest_normal = quiet.wrapping_sub(inf) * 2;
        for v in [
            1,
            2,
            smallest_normal - 1,
            smallest_normal,
            smallest_normal + 1,
            inf - 1,
        ] {
            for sign in [0, high] {
                assert_eq!(read(&show(v | sign)), Some(v | sign));
            }
        }
    }
    assert_eq!(
        format(5, 0x0123456789ABCDEF, 8, 64, false),
        "3.5127005640885037E-303"
    );
    assert_eq!(format(5, 0x89ABCDEF, 8, 32, false), "-4.136041E-33");
    assert_eq!(format(5, 0x64, 8, 64, false), "4.94065645841247E-322");
    assert_eq!(format(5, 1e-5f64.to_bits(), 8, 64, false), "1E-05");
    assert_eq!(format(5, 1e-4f64.to_bits(), 8, 64, false), "0.0001");
    assert_eq!(format(5, 1e15f64.to_bits(), 8, 64, false), "1E+15");
}

#[test]
fn round_to_nearest_ties_to_even() {
    for (width, one, half, next_half) in [
        (
            32,
            0x3F800000u64,
            "1.000000059604644775390625",
            "1.000000178813934326171875",
        ),
        (
            64,
            0x3FF0000000000000,
            "1.00000000000000011102230246251565404236316680908203125",
            "1.00000000000000033306690738754696212708950042724609375",
        ),
    ] {
        for negative in [false, true] {
            let sign = if negative { 1u64 << (width - 1) } else { 0 };
            let read = |s: &str| {
                let input = if negative {
                    format!("-{s}")
                } else {
                    s.to_string()
                };
                parse(5, &input, 8, width, false)
            };
            assert_eq!(read(half), Some(sign | one));
            assert_eq!(read(&format!("{half}1")), Some(sign | (one + 1)));
            assert_eq!(read(next_half), Some(sign | (one + 2)));
        }
    }
}

#[test]
fn guidance_matches_width_and_order() {
    for width in [32, 64] {
        for id in 0..8 {
            let little = guidance(id, width, false);
            let big = guidance(id, width, true);
            assert!(!little.is_empty());
            if id >= 6 {
                assert!(little.contains("least significant"));
                assert!(big.contains("most significant"));
            } else {
                assert_eq!(little, big);
            }
        }
        assert!(guidance(1, width, false).contains(&limit(width).to_string()));
    }
}

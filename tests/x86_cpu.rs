//! Optional Windows x64 differential test. Run with .\check-cpu.ps1.
//! The desktop app has no dependency on the generated CPU reference module.
#![cfg(all(windows, target_arch = "x86_64"))]

use asm_calculator::x86::{branches, groups, run, Answer, Flag};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows_sys::Win32::Foundation::FreeLibrary;
use windows_sys::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

#[repr(C)]
#[derive(Debug, Default)]
struct Snapshot {
    seed: u64,
    count: u64,
    result: u64,
    high: u64,
    flags: u64,
    jumps: [u8; 16],
}

type Observe = unsafe extern "system" fn(u32, u64, u64, *mut Snapshot);
const _: () = assert!(std::mem::size_of::<Snapshot>() == 56);

// Numeric selectors in tests/hardware/Reference.asm are deliberately independent
// of the order in the UI. Legacy packed-decimal adjustments run in Decimal.exe instead.
const OPS: &str = "ADD ADC SUB SBB INC DEC NEG CMP MUL IMUL DIV IDIV \
    AND OR XOR TEST NOT SHL SHR SAR ROL ROR RCL RCR SHLD SHRD BT BTS BTR BTC \
    BSF BSR BSWAP POPCNT LZCNT TZCNT BLSI BLSR CBW CWDE CWD CDQ CDQE CQO";
const FLAG_BITS: [u32; 6] = [0, 2, 4, 6, 7, 11];
const FLAG_NAMES: [&str; 6] = ["CF", "PF", "AF", "ZF", "SF", "OF"];

// Architectural policy for the six status flags in Intel SDM volume 2.
// d = defined, k = kept, u = undefined. Never infer these from a CPU sample.
fn effects(name: &str, count: u32) -> &'static [u8; 6] {
    match name {
        "ADD" | "ADC" | "SUB" | "SBB" | "NEG" | "CMP" | "POPCNT" => b"dddddd",
        "INC" | "DEC" => b"kddddd",
        "MUL" | "IMUL" => b"duuuud",
        "DIV" | "IDIV" => b"uuuuuu",
        "AND" | "OR" | "XOR" | "TEST" => b"dduddd",
        "NOT" | "BSWAP" | "CBW" | "CWDE" | "CDQE" | "CWD" | "CDQ" | "CQO" => b"kkkkkk",
        "SHL" | "SHR" | "SAR" | "SHLD" | "SHRD" => match count {
            0 => b"kkkkkk",
            1 => b"dduddd",
            _ => b"dduddu",
        },
        "ROL" | "ROR" | "RCL" | "RCR" => match count {
            0 => b"kkkkkk",
            1 => b"dkkkkd",
            _ => b"dkkkku",
        },
        "BT" | "BTS" | "BTR" | "BTC" => b"duukuu",
        "BSF" | "BSR" => b"uuuduu",
        "LZCNT" | "TZCNT" => b"duuduu",
        "BLSI" | "BLSR" => b"duuddd",
        "DAA" | "DAS" => b"dddddu",
        _ => panic!("Missing reference policy for {name}"),
    }
}

#[derive(Default)]
struct Totals {
    rows: usize,
    faults: usize,
    defined: usize,
    preserved: usize,
    undefined: usize,
    jumps: usize,
    unknown: usize,
}

fn compare(
    op: &str,
    width: u32,
    a: u64,
    b: u64,
    result: Answer,
    cpu: &Snapshot,
    totals: &mut Totals,
) {
    let mask = u64::MAX >> (64 - width);
    let low = cpu.result & mask;
    let high = cpu.high & mask;
    // CMP and TEST have no physical destination. Check their displayed
    // intermediate values separately, and always take flags from the CPU.
    let (value, extra) = match op {
        "CMP" => (Some(a.wrapping_sub(b) & mask), None),
        "TEST" => (Some(a & b), None),
        "MUL" | "IMUL" => (
            Some(low),
            Some((if width == 32 { "High 32" } else { "High 64" }, high)),
        ),
        "DIV" | "IDIV" => (Some(low), Some(("Remainder", high))),
        "CWD" => (Some(high & 0xffff), Some(("AX", low & 0xffff))),
        "CDQ" => (Some(high & 0xffff_ffff), Some(("EAX", low & 0xffff_ffff))),
        "CQO" => (Some(high), Some(("RAX", low))),
        "BSF" | "BSR" if a == 0 => (None, None),
        _ => (Some(low), None),
    };
    assert_eq!(
        (result.value, result.extra),
        (value, extra),
        "{op}/{width} A={a:X} B={b:X} {cpu:X?}"
    );
    let policy = effects(op, cpu.count as u32 % width);
    for (index, &position) in FLAG_BITS.iter().enumerate() {
        let bit = 1u64 << position;
        let observed = if cpu.flags & bit == 0 {
            Flag::Clear
        } else {
            Flag::Set
        };
        let expected = match policy[index] {
            b'd' => {
                totals.defined += 1;
                observed
            }
            b'k' => {
                totals.preserved += 1;
                assert_eq!(
                    cpu.flags & bit,
                    cpu.seed & bit,
                    "{op} changed {}",
                    FLAG_NAMES[index]
                );
                if index == 0 {
                    observed
                } else {
                    Flag::Kept
                }
            }
            b'u' => {
                totals.undefined += 1;
                Flag::Undefined
            }
            _ => unreachable!(),
        };
        assert_eq!(
            result.flags[index], expected,
            "{} {op}/{width} A={a:X} B={b:X} {cpu:X?}",
            FLAG_NAMES[index]
        );
    }
    if !matches!(op, "DAA" | "DAS") {
        for (index, taken) in branches(result.flags).iter().enumerate() {
            if let Some(taken) = taken {
                totals.jumps += 1;
                assert_eq!(
                    *taken,
                    cpu.jumps[index] != 0,
                    "SETcc {index} {op}/{width} A={a:X} B={b:X} {cpu:X?}"
                );
            } else {
                totals.unknown += 1;
            }
        }
    }
    totals.rows += 1;
}

fn decimal_cases(path: &Path, totals: &mut Totals) {
    let bytes = std::fs::read(path.join("decimal.bin"))
        .expect("Run check-cpu.ps1 to generate x86 decimal samples.");
    assert_eq!(bytes.len(), 2048 * 8);
    for (i, record) in bytes.as_chunks::<8>().0.iter().enumerate() {
        let name = if i < 1024 { "DAA" } else { "DAS" };
        let a = 0x1234_0000 | (i as u8 as u64);
        let cpu = Snapshot {
            result: u32::from_le_bytes(record[..4].try_into().unwrap()) as u64,
            flags: u32::from_le_bytes(record[4..].try_into().unwrap()) as u64,
            seed: ((i >> 8) & 1 | (i >> 5) & 16) as u64,
            ..Default::default()
        };
        let answer = run(name, a, 0, i & 256 != 0, 1, 32, i & 512 != 0).unwrap();
        compare(name, 32, a, 0, answer, &cpu, totals);
    }
}

fn samples(observe: Observe, width: u32, totals: &mut Totals) {
    let mask = u64::MAX >> (64 - width);
    let sign = 1u64 << (width - 1);
    let edges = [
        0,
        1,
        2,
        3,
        7,
        8,
        15,
        16,
        17,
        30,
        31,
        32,
        33,
        62,
        63,
        64,
        65,
        99,
        127,
        128,
        255,
        256,
        0xaaaa_aaaa_aaaa_aaaa & mask,
        0x5555_5555_5555_5555 & mask,
        sign - 1,
        sign,
        sign + 1,
        mask - 1,
        mask,
    ];
    let mut seed = 0xb1dc_f14a_9013_453du64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let length = edges.len();
    let size = if width == 32 { 42 } else { 44 };
    let expected: Vec<_> = OPS.split_whitespace().take(size).collect();
    let actual: Vec<_> = groups(width)
        .iter()
        .flat_map(|g| g.split_whitespace())
        .take(size)
        .collect();
    assert_eq!(actual, expected);
    for (index, &name) in expected.iter().enumerate() {
        let code = index as u32 + if width == 64 { 100 } else { 0 };
        for t in 0..length * length + 4096 {
            let edge = t < length * length;
            let (a, b) = if edge {
                (edges[t / length], edges[t % length])
            } else {
                (next() & mask, next() & mask)
            };
            let count = if matches!(name, "SHLD" | "SHRD") {
                if edge {
                    edges[(t / length + t % length) % length] as u8
                } else {
                    t as u8
                }
            } else {
                b as u8
            };
            for carry in [false, true] {
                let mut cpu = Snapshot {
                    seed: (next() & 0x8d4) | u64::from(carry),
                    count: count as u64,
                    ..Default::default()
                };
                let got = run(name, a, b, carry, count as u32, width, false);
                // Faulting IDIV/DIV never yield values. Check the error in software only.
                if (matches!(name, "DIV" | "IDIV") && b == 0)
                    || (name == "IDIV" && a == sign && b == mask)
                {
                    assert!(got.is_err(), "Expected division fault for {name}/{width}");
                    totals.faults += 1;
                    continue;
                }
                // SAFETY: the fixed selector table above matches Reference.asm. The
                // seven-slot record is initialized, and faulting inputs are excluded.
                unsafe { observe(code, a, b, &mut cpu) };
                compare(name, width, a, b, got.unwrap(), &cpu, totals);
            }
        }
    }
}

#[test]
#[ignore = "Run check-cpu.ps1 to build the optional x86 and x64 hardware references."]
fn cpu_reference() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/x86-cpu");
    let mut totals = Totals::default();
    decimal_cases(&folder, &mut totals);
    let dll = folder.join("Reference.dll");
    let name: Vec<_> = dll.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: the test script builds this exact fixture from Reference.asm.
    // Bind only the matching x64 ABI, and retain the module for the entire test.
    let module = unsafe {
        LoadLibraryExW(
            name.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
        )
    };
    assert!(
        !module.is_null(),
        "Cannot open {}: {}",
        dll.display(),
        std::io::Error::last_os_error()
    );
    let observe: Observe = unsafe {
        let symbol =
            GetProcAddress(module, c"Observe".as_ptr().cast()).expect("Missing Observe export");
        std::mem::transmute(symbol)
    };
    for width in [32, 64] {
        let start = if width == 32 { 0 } else { totals.rows };
        samples(observe, width, &mut totals);
        println!(
            "{width}-bit: 44 instructions, {} CPU observations",
            totals.rows - start
        );
    }
    // SAFETY: no further calls into the reference fixture are made.
    unsafe { FreeLibrary(module) };
    assert_eq!(totals.rows, 850_976);
    assert_eq!(totals.faults, 236);
    println!(
        "{} x86 CPU observations and {} expected division faults",
        totals.rows, totals.faults
    );
    println!(
        "Flags: {} defined, {} preserved, {} undefined",
        totals.defined, totals.preserved, totals.undefined
    );
    println!(
        "SETcc: {} determined, {} unknown",
        totals.jumps, totals.unknown
    );
}

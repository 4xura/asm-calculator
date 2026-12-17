#![no_std]

extern crate alloc;

pub mod arm;

#[cfg(all(windows, target_env = "msvc"))]
mod decimal;
mod instruction;
pub mod model;
pub mod values;
pub mod view;
pub mod x86;

pub fn mask(width: u32) -> u64 {
    match width {
        32 => u32::MAX as u64,
        64 => u64::MAX,
        _ => panic!("expected a 32-bit or 64-bit word"),
    }
}

pub fn signed(x: u64, width: u32) -> i64 {
    if width == 32 {
        x as i32 as i64
    } else {
        x as i64
    }
}

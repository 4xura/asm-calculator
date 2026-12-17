//! Shared desktop state and commands. UI events never modify the arithmetic engines.
use crate::{arm, mask, values, x86};
use alloc::{
    borrow::ToOwned,
    string::{String, ToString},
};

pub mod id {
    pub const CALC: u16 = 1;
    pub const CONV: u16 = 2;
    pub const X86: u16 = 3;
    pub const ARM: u16 = 4;
    pub const LE: u16 = 5;
    pub const BE: u16 = 6;
    pub const W32: u16 = 7;
    pub const W64: u16 = 8;
    pub const PIN: u16 = 9;
    pub const THEME: u16 = 10;
    pub const HELP: u16 = 11;
    pub const HEX: u16 = 12;
    pub const DEC: u16 = 13;
    pub const SWAP: u16 = 14;
    pub const CLEAR: u16 = 15;
    pub const A: u16 = 16;
    pub const B: u16 = 17;
    pub const COUNT: u16 = 18;
    pub const OPEN_A: u16 = 19;
    pub const OPEN_B: u16 = 20;
    pub const TO_A: u16 = 21;
    pub const TO_B: u16 = 22;
    pub const CONVERT: u16 = 23;
    pub const COPY: u16 = 24;
    pub const CF: u16 = 25;
    pub const AF: u16 = 26;
    pub const A32: u16 = 27;
    pub const A64: u16 = 28;
    pub const COND: u16 = 29;
    pub const NZCV: u16 = 30;
    pub const RESULT: u16 = 40;
    pub const EXTRA: u16 = 44;
    pub const SEND_A: u16 = 45;
    pub const SEND_B: u16 = 46;
    pub const RESET: u16 = 47;
    pub const BASE: u16 = 48;
    pub const FIELD: u16 = 50;
    pub const LAST_FIELD: u16 = 57;
    pub const ROW_COPY: u16 = 60;
    pub const LAST_COPY: u16 = 67;
    pub const OP: u16 = 70;
    pub const LAST_OP: u16 = 113;
    pub const BIT: u16 = 120;
    pub const LAST_BIT: u16 = 183;
    pub const TRANSFORM: u16 = 190;
    pub const LAST_TRANSFORM: u16 = 199;
    pub const FLAG: u16 = 200;
    pub const JUMP: u16 = 210;
    pub const OPCODE: u16 = 230;
    pub const STATUS: u16 = 231;
    pub const SUMMARY: u16 = 232;
    pub const ERROR: u16 = 233;
    pub const LABEL: u16 = 240;
}
use id::*;

pub const CODES: [&str; 14] = [
    "EQ", "NE", "CS", "CC", "MI", "PL", "VS", "VC", "HI", "LS", "GE", "LT", "GT", "LE",
];
pub const ACTIONS: [&str; 10] = [
    "SHL", "SHR", "SAR", "ROL", "ROR", "NOT", "BSWAP", "REV bits", "− 1", "+ 1",
];

#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Focus(u16),
    Copy(String),
    Help,
    Pin,
    Notice(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub enum Outcome {
    X86(x86::Answer),
    Arm(arm::Answer),
    Error(&'static str),
}
impl Outcome {
    pub fn value(self) -> Option<u64> {
        match self {
            Self::X86(x) => x.value,
            Self::Arm(x) => Some(x.value),
            Self::Error(_) => None,
        }
    }
    pub fn extra(self) -> Option<(&'static str, u64)> {
        if let Self::X86(x) = self {
            x.extra
        } else {
            None
        }
    }
}

pub struct Model {
    pub arm: bool,
    pub converter: bool,
    pub be: bool,
    pub width: u32,
    pub light: bool,
    pub pinned: bool,
    pub hex: bool,
    pub carry: bool,
    pub aux: bool,
    pub nzcv: u8,
    pub condition: u8,
    pub count: String,
    pub inputs: [String; 2],
    saved: [u64; 2],
    prefer_a32: bool,
    choices: [&'static str; 2],
    pub radix: u32,
    word: u64,
    editing: Option<(usize, String)>,
    pub invalid: Option<usize>,
}
impl Default for Model {
    fn default() -> Self {
        Self {
            arm: false,
            converter: false,
            be: false,
            width: 64,
            light: false,
            pinned: false,
            hex: true,
            carry: false,
            aux: false,
            nzcv: 0,
            condition: 0,
            count: "1".into(),
            inputs: ["7FFFFFFFFFFFFFFF".into(), "1".into()],
            saved: [i64::MAX as u64, 1],
            prefer_a32: false,
            choices: ["ADD", "ADDS"],
            radix: 8,
            word: 0x0123456789abcdef,
            editing: None,
            invalid: None,
        }
    }
}
impl Model {
    pub fn a32(&self) -> bool {
        self.arm && self.prefer_a32 && self.width == 32
    }
    pub fn op(&self) -> &'static str {
        self.choices[self.arm as usize]
    }
    pub fn groups(&self) -> &'static [&'static str] {
        if self.arm {
            arm::groups(self.width, self.a32())
        } else {
            x86::groups(self.width)
        }
    }
    pub fn hint(&self, op: &str) -> &'static str {
        if self.arm {
            arm::hint(op)
        } else {
            x86::hint(op)
        }
    }
    pub fn unary(&self) -> bool {
        if self.arm {
            arm::unary(self.op())
        } else {
            x86::unary(self.op())
        }
    }
    pub fn double_shift(&self) -> bool {
        matches!(self.op(), "SHLD" | "SHRD")
    }
    pub fn operand(&self, i: usize) -> Option<u64> {
        values::integer(
            &self.inputs[i],
            if self.hex { 16 } else { 10 },
            true,
            self.width,
        )
    }
    pub fn count_value(&self) -> Option<u64> {
        values::integer(&self.count, 10, false, 64)
    }
    pub fn fmt(&self, i: usize, x: u64) -> String {
        values::format(i, x, self.radix, self.width, self.be)
    }
    pub fn word(&self) -> u64 {
        self.word & mask(self.width)
    }
    pub fn order(&self) -> &'static str {
        if self.be {
            "BE"
        } else {
            "LE"
        }
    }
    pub fn field(&self, i: usize) -> String {
        if let Some((src, s)) = &self.editing {
            if i == *src {
                return s.clone();
            }
        }
        self.fmt(i, self.word())
    }
    pub fn output(&self) -> Outcome {
        let Some(a) = self.operand(0) else {
            return Outcome::Error("Enter a valid value for A.");
        };
        let b = if self.unary() {
            0
        } else if let Some(b) = self.operand(1) {
            b
        } else {
            return Outcome::Error("Enter a valid value for B.");
        };
        if self.arm {
            return match arm::run(
                self.op(),
                a,
                b,
                self.width,
                self.a32(),
                self.nzcv,
                self.condition,
            ) {
                Ok(x) => Outcome::Arm(x),
                Err(e) => Outcome::Error(e),
            };
        }
        let n = if self.double_shift() {
            let Some(n) = self.count_value() else {
                return Outcome::Error("Enter a nonnegative decimal count.");
            };
            n as u32
        } else {
            1
        };
        match x86::run(self.op(), a, b, self.carry, n, self.width, self.aux) {
            Ok(x) => Outcome::X86(x),
            Err(e) => Outcome::Error(e),
        }
    }
    pub fn description(&self) -> String {
        let op = self.op();
        if matches!(op, "CSEL" | "CSINC" | "CSINV" | "CSNEG") {
            let pick = if arm::holds(self.condition, self.nzcv) {
                "A"
            } else {
                match op {
                    "CSINC" => "B + 1",
                    "CSINV" => "NOT B",
                    "CSNEG" => "−B",
                    _ => "B",
                }
            };
            return [CODES[self.condition as usize], "  ·  Select ", pick].concat();
        }
        let mut s = self.hint(op).to_owned();
        if matches!(op, "SDIV" | "UDIV") && self.operand(1) == Some(0) {
            return "Zero divisor · traps disabled".into();
        }
        let n = match op {
            "SHLD" | "SHRD" => self.count_value(),
            "SHL" | "SHR" | "SAR" | "ROL" | "ROR" | "RCL" | "RCR" | "BT" | "BTS" | "BTC"
            | "BTR" | "LSL" | "LSLS" | "LSR" | "LSRS" | "ASR" | "ASRS" | "RORS" => self.operand(1),
            _ => None,
        };
        if let Some(n) = n {
            let mask = if self.a32() {
                255
            } else {
                self.width as u64 - 1
            };
            s.push_str("  ·  ");
            s.push_str(&(n & mask).to_string());
        }
        s
    }
    fn repr(&self, x: u64) -> String {
        let x = x & mask(self.width);
        if self.hex {
            values::base_text(x, 16, 1)
        } else {
            x.to_string()
        }
    }
    fn normalize(&mut self) {
        self.inputs = self.saved.map(|x| self.repr(x));
    }
    fn set_operand(&mut self, i: usize, word: u64) -> Effect {
        self.converter = false;
        self.saved[i] = word & mask(self.width);
        self.inputs[i] = self.repr(word);
        Effect::Focus(A + i as u16)
    }
    fn set_word(&mut self, word: u64) {
        self.word = word & mask(self.width);
        self.invalid = None;
        self.editing = None;
    }
    pub fn edit(&mut self, id: u16, s: String) {
        match id {
            A | B => {
                let i = (id - A) as usize;
                self.inputs[i] = s;
                if let Some(x) = self.operand(i) {
                    self.saved[i] = x
                }
            }
            COUNT => self.count = s,
            FIELD..=LAST_FIELD => {
                let i = (id - FIELD) as usize;
                match values::parse(i, &s, self.radix, self.width, self.be) {
                    Some(x) => {
                        self.word = x;
                        self.invalid = None
                    }
                    None => self.invalid = Some(i),
                }
                self.editing = Some((i, s));
            }
            _ => {}
        }
    }
    pub fn normalize_field(&mut self, escape: bool) {
        if escape || self.invalid.is_none() {
            self.invalid = None;
            self.editing = None;
        }
    }
    pub fn choose(&mut self, id: u16, index: u32) {
        match id {
            COND if index < 14 => self.condition = index as u8,
            BASE if index < 35 => {
                self.radix = index + 2;
                if self.invalid.is_none() || self.invalid == Some(4) {
                    self.normalize_field(true);
                }
            }
            _ => {}
        }
    }
    fn sync_op(&mut self) -> Effect {
        if !self
            .groups()
            .iter()
            .flat_map(|s| s.split(' '))
            .any(|s| s == self.op())
        {
            self.choices[self.arm as usize] = if self.arm { "ADDS" } else { "ADD" };
            Effect::Notice(if self.arm { "Using ADDS" } else { "Using ADD" })
        } else {
            Effect::None
        }
    }
    fn open(&mut self, x: u64) -> Effect {
        self.set_word(x);
        self.converter = true;
        Effect::Focus(FIELD)
    }
    fn transform(&mut self, index: usize) {
        let x = self.word();
        let result = match index {
            7 => x.reverse_bits() >> (64 - self.width),
            n => {
                let name = match n {
                    8 => "DEC",
                    9 => "INC",
                    _ => ACTIONS[n],
                };
                x86::run(name, x, 1, false, 1, self.width, false)
                    .ok()
                    .and_then(|a| a.value)
                    .unwrap_or(x)
            }
        };
        self.set_word(result);
    }
    pub fn act(&mut self, id: u16) -> Effect {
        match id {
            CALC | CONV => {
                self.converter = id == CONV;
                return Effect::Focus(if self.converter { FIELD } else { A });
            }
            X86 | ARM => {
                self.arm = id == ARM;
                return self.sync_op();
            }
            A32 | A64 if self.arm && self.width == 32 => {
                self.prefer_a32 = id == A32;
                return self.sync_op();
            }
            LE | BE => {
                if self.be == (id == BE) {
                    return Effect::None;
                }
                if let Some(i @ (6 | 7)) = self.invalid {
                    self.converter = true;
                    return Effect::Focus(FIELD + i as u16);
                }
                self.be = id == BE;
                if matches!(self.editing, Some((6 | 7, _))) {
                    self.editing = None;
                }
                return Effect::Notice(if self.be {
                    "Big endian"
                } else {
                    "Little endian"
                });
            }
            W32 | W64 => {
                let width = if id == W32 { 32 } else { 64 };
                if width == self.width {
                    return Effect::None;
                }
                if let Some(i) = self.invalid {
                    self.converter = true;
                    return Effect::Focus(FIELD + i as u16);
                }
                for i in 0..2 {
                    if self.operand(i).is_none() {
                        self.converter = false;
                        return Effect::Focus(A + i as u16);
                    }
                }
                self.width = width;
                self.normalize();
                self.editing = None;
                return match self.sync_op() {
                    Effect::None => Effect::Notice(if width == 32 {
                        "Low 32 bits"
                    } else {
                        "64-bit words"
                    }),
                    e => e,
                };
            }
            PIN => {
                self.pinned = !self.pinned;
                return Effect::Pin;
            }
            THEME => self.light = !self.light,
            HELP => return Effect::Help,
            HEX | DEC => {
                if self.hex == (id == HEX) {
                    return Effect::None;
                }
                if self.operand(0).is_none() || self.operand(1).is_none() {
                    return Effect::Notice("Check operands");
                }
                self.hex = id == HEX;
                self.normalize()
            }
            SWAP => {
                self.saved.swap(0, 1);
                self.inputs.swap(0, 1)
            }
            CLEAR => {
                self.saved = [0, 0];
                self.normalize();
                self.count = "1".into();
                self.carry = false;
                self.aux = false;
                self.nzcv = 0;
                return Effect::Focus(A);
            }
            CF => self.carry = !self.carry,
            AF => self.aux = !self.aux,
            NZCV..=33 => self.nzcv ^= 8 >> (id - NZCV),
            OP..=LAST_OP => {
                if let Some(op) = self
                    .groups()
                    .iter()
                    .flat_map(|s| s.split(' '))
                    .nth((id - OP) as usize)
                {
                    self.choices[self.arm as usize] = op
                }
            }
            OPEN_A | OPEN_B => {
                if let Some(x) = self.operand((id - OPEN_A) as usize) {
                    return self.open(x);
                }
            }
            TO_A | TO_B | CONVERT | COPY | RESULT..=EXTRA => {
                let answer = self.output();
                if let Some(x) = answer.value() {
                    return match id {
                        TO_A | TO_B => self.set_operand((id - TO_A) as usize, x),
                        CONVERT => self.open(x),
                        EXTRA => Effect::Copy(if let Some((_, high)) = answer.extra() {
                            self.fmt(0, high)
                        } else {
                            self.fmt(7, x)
                        }),
                        COPY => Effect::Copy(self.fmt(0, x)),
                        _ => Effect::Copy(self.fmt((id - RESULT) as usize, x)),
                    };
                }
            }
            RESET => {
                self.set_word(0);
                return Effect::Focus(FIELD);
            }
            _ if self.invalid.is_some() => {}
            SEND_A | SEND_B => return self.set_operand((id - SEND_A) as usize, self.word()),
            BIT..=LAST_BIT if ((id - BIT) as u32) < self.width => {
                self.set_word(self.word() ^ (1u64 << (id - BIT)))
            }
            TRANSFORM..=LAST_TRANSFORM => self.transform((id - TRANSFORM) as usize),
            ROW_COPY..=LAST_COPY => {
                return Effect::Copy(self.fmt((id - ROW_COPY) as usize, self.word()))
            }
            _ => {}
        }
        Effect::None
    }
}

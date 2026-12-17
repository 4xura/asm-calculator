//! Window layout in device-independent coordinates. Win32 controls and the
//! offscreen renderer consume the same scene, including focus and hit areas.
use crate::{
    arm,
    model::{id::*, Model, Outcome, ACTIONS, CODES},
    values,
    x86::{self, Flag},
};
use alloc::{
    borrow::{Cow, ToOwned},
    string::{String, ToString},
    vec::Vec,
};
pub const WIDTH: i32 = 740;
pub const HEIGHT: i32 = 506;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect(pub i32, pub i32, pub i32, pub i32);
pub use Rect as R;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Block,
    Text,
    Tab,
    Tool,
    Segment,
    Key,
    Check,
    Edit,
    Combo,
    Value,
    Status,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Blank,
    Calc,
    Convert,
    Swap,
    Copy,
    Clear,
    Arrow,
    Pin,
    Sun,
    Moon,
    Help,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Font {
    Label,
    Body,
    Title,
    Strong,
    Code,
    Mono,
    MonoBig,
    Key,
    Number,
    Result,
    Small,
    Header,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ink {
    Canvas,
    Bar,
    Palette,
    Readout,
    Inset,
    Key,
    Hover,
    Rule,
    Edge,
    Text,
    Secondary,
    Muted,
    Accent,
    Highlight,
    On,
    Tint,
    Focus,
    Error,
}
impl Ink {
    pub fn rgb(self, light: bool) -> u32 {
        let pair = match self {
            Self::Canvas => (0x171d27, 0xf9fafc),
            Self::Bar => (0x11161e, 0xf1f4f7),
            Self::Palette => (0x141a23, 0xeff3f7),
            Self::Readout => (0x0f151d, 0xffffff),
            Self::Inset => (0x0d131b, 0xffffff),
            Self::Key => (0x26303e, 0xdfe6ed),
            Self::Hover => (0x364559, 0xcfdce8),
            Self::Rule => (0x323d4d, 0xccd6e1),
            Self::Edge => (0x5a6c81, 0x8192a5),
            Self::Text => (0xeef2f8, 0x122031),
            Self::Secondary => (0xc9d4e2, 0x34465b),
            Self::Muted => (0xa2b1c4, 0x526478),
            Self::Accent => (0x62e3af, 0x006346),
            Self::Highlight => (0x54d5a1, 0x087454),
            Self::On => (0x06271e, 0xffffff),
            Self::Tint => (0x193d35, 0xd3efe5),
            Self::Focus => (0x9ecaff, 0x1349ac),
            Self::Error => (0xff958c, 0xaf242e),
        };
        if light {
            pair.1
        } else {
            pair.0
        }
    }
}
use Font as F;
use Ink as C;
use Kind as K;

#[derive(Debug, PartialEq, Eq)]
pub struct Node {
    pub id: u16,
    pub rect: Rect,
    pub kind: Kind,
    pub text: Cow<'static, str>,
    pub tip: Cow<'static, str>,
    pub font: Font,
    pub ink: Ink,
    pub fill: Option<Ink>,
    pub border: Option<Ink>,
    pub icon: Icon,
    pub active: bool,
    pub enabled: bool,
    pub center: bool,
    pub invalid: bool,
}
impl Node {
    fn new(
        id: u16,
        rect: Rect,
        kind: Kind,
        text: impl Into<Cow<'static, str>>,
        font: Font,
        ink: Ink,
    ) -> Self {
        Self {
            id,
            rect,
            kind,
            text: text.into(),
            tip: Cow::Borrowed(""),
            font,
            ink,
            fill: None,
            border: None,
            icon: Icon::Blank,
            active: false,
            enabled: true,
            center: false,
            invalid: false,
        }
    }
    fn tip(mut self, s: impl Into<Cow<'static, str>>) -> Self {
        self.tip = s.into();
        self
    }
    fn fill(mut self, c: Ink) -> Self {
        self.fill = Some(c);
        self
    }
    fn active(mut self, v: bool) -> Self {
        self.active = v;
        self
    }
    fn enabled(mut self, v: bool) -> Self {
        self.enabled = v;
        self
    }
    fn centered(mut self) -> Self {
        self.center = true;
        self
    }
    fn icon(mut self, icon: Icon) -> Self {
        self.icon = icon;
        self
    }
    fn ink(mut self, ink: Ink) -> Self {
        self.ink = ink;
        self
    }
    pub fn name(&self) -> &str {
        if self.text.is_empty() && self.kind != K::Edit {
            &self.tip
        } else {
            &self.text
        }
    }
}

#[derive(Default)]
pub struct Scene {
    pub nodes: Vec<Node>,
    pub binary: Option<String>,
}
impl Scene {
    pub fn new(m: &Model, notice: &str) -> Self {
        let mut s = Self {
            nodes: Vec::with_capacity(158),
            binary: m.converter.then(|| m.fmt(3, m.word())),
        };
        s.toolbar(m, notice);
        if m.converter {
            s.converter(m)
        } else {
            s.calculator(m)
        }
        s
    }
    pub fn get(&self, id: u16) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    fn push(&mut self, n: Node) {
        self.nodes.push(n)
    }
    fn block(&mut self, r: Rect, c: Ink) {
        self.push(Node::new(0, r, K::Block, "", F::Body, c).fill(c))
    }
    fn label(&mut self, r: Rect, s: impl Into<Cow<'static, str>>, f: Font, c: Ink) {
        self.push(Node::new(0, r, K::Text, s, f, c))
    }
    fn title(&mut self, r: Rect, s: &'static str) {
        self.label(r, s, F::Title, C::Text)
    }
    fn note(&mut self, r: Rect, s: impl Into<Cow<'static, str>>) {
        self.label(r, s, F::Label, C::Muted)
    }
    fn tool(
        &mut self,
        id: u16,
        r: Rect,
        icon: Icon,
        caption: &'static str,
        tip: impl Into<Cow<'static, str>>,
        enabled: bool,
    ) {
        self.push(
            Node::new(id, r, K::Tool, caption, F::Strong, C::Secondary)
                .icon(icon)
                .centered()
                .tip(tip)
                .enabled(enabled),
        );
    }
    fn choice(
        &mut self,
        r: Rect,
        first: u16,
        labels: [&'static str; 2],
        second: bool,
        tips: [&'static str; 2],
    ) {
        let R(x, y, w, h) = r;
        let mut frame = Node::new(0, r, K::Block, "", F::Body, C::Rule).fill(C::Inset);
        frame.border = Some(C::Rule);
        self.push(frame);
        for i in 0..2 {
            let ww = (w - 6) / 2;
            self.push(
                Node::new(
                    first + i as u16,
                    R(x + 3 + i as i32 * ww, y + 3, ww, h - 6),
                    K::Segment,
                    labels[i],
                    if first == HEX || first == A32 {
                        F::Small
                    } else {
                        F::Strong
                    },
                    C::Secondary,
                )
                .tip(tips[i])
                .active((i == 1) == second)
                .centered(),
            );
        }
    }
    fn check(&mut self, id: u16, r: Rect, name: &'static str, on: bool, tip: &'static str) {
        self.push(
            Node::new(id, r, K::Check, name, F::Label, C::Secondary)
                .active(on)
                .tip(tip),
        );
    }
    fn field(
        &mut self,
        id: u16,
        r: Rect,
        s: impl Into<Cow<'static, str>>,
        f: Font,
        valid: bool,
        tip: impl Into<Cow<'static, str>>,
    ) -> Node {
        let mut n = Node::new(id, r, K::Edit, s, f, C::Text)
            .fill(C::Inset)
            .tip(tip);
        n.invalid = !valid;
        n
    }
    fn combo(&mut self, id: u16, r: Rect, s: impl Into<Cow<'static, str>>, tip: &'static str) {
        self.push(
            Node::new(id, r, K::Combo, s, F::Label, C::Text)
                .fill(C::Key)
                .tip(tip),
        )
    }
    fn toolbar(&mut self, m: &Model, notice: &str) {
        self.block(R(0, 0, 740, 41), C::Bar);
        self.block(R(0, 41, 740, 1), C::Rule);
        self.push(
            Node::new(
                CALC,
                R(6, 0, 111, 41),
                K::Tab,
                "Calculator",
                F::Title,
                C::Muted,
            )
            .icon(Icon::Calc)
            .active(!m.converter)
            .centered()
            .tip("Calculator    Ctrl+1"),
        );
        self.push(
            Node::new(
                CONV,
                R(117, 0, 111, 41),
                K::Tab,
                "Converter",
                F::Title,
                C::Muted,
            )
            .icon(Icon::Convert)
            .active(m.converter)
            .centered()
            .tip("Converter    Ctrl+2"),
        );
        self.choice(
            R(235, 6, 90, 29),
            X86,
            ["x86", "ARM"],
            m.arm,
            ["x86 instructions    Ctrl+I", "ARM instructions    Ctrl+I"],
        );
        self.push(
            Node::new(
                0,
                R(327, 0, 89, 41),
                K::Text,
                if notice.is_empty() {
                    Cow::Borrowed("Byte order")
                } else {
                    Cow::Owned(notice.to_owned())
                },
                F::Label,
                if notice.is_empty() {
                    C::Muted
                } else {
                    C::Accent
                },
            )
            .centered(),
        );
        self.choice(
            R(418, 6, 76, 29),
            LE,
            ["LE", "BE"],
            m.be,
            [
                "Little endian · least significant byte first in Bytes and ASCII.   Ctrl+E",
                "Big endian · most significant byte first in Bytes and ASCII.   Ctrl+E",
            ],
        );
        self.choice(
            R(505, 6, 114, 29),
            W32,
            ["32-bit", "64-bit"],
            m.width == 64,
            [
                "Use the low 32 bits    Ctrl+3",
                "Use 64-bit words    Ctrl+6",
            ],
        );
        self.block(R(631, 12, 1, 17), C::Rule);
        self.push(
            Node::new(PIN, R(640, 6, 30, 28), K::Tool, "", F::Body, C::Secondary)
                .centered()
                .icon(Icon::Pin)
                .active(m.pinned)
                .tip(if m.pinned {
                    "Unpin window"
                } else {
                    "Always on top"
                }),
        );
        self.tool(
            THEME,
            R(670, 6, 30, 28),
            if m.light { Icon::Moon } else { Icon::Sun },
            "",
            if m.light {
                "Switch to dark theme"
            } else {
                "Switch to light theme"
            },
            true,
        );
        self.tool(
            HELP,
            R(700, 6, 30, 28),
            Icon::Help,
            "",
            "Quick help    F1",
            true,
        );
    }
    fn calculator(&mut self, m: &Model) {
        self.block(R(468, 42, 272, 464), C::Palette);
        self.block(R(468, 42, 1, 464), C::Rule);
        self.block(R(0, 157, 468, 1), C::Rule);
        self.block(R(0, 158, 468, 175), C::Readout);
        self.block(R(0, 333, 468, 1), C::Rule);
        self.title(R(15, 51, 69, 27), "Operands");
        self.choice(
            R(85, 51, 88, 27),
            HEX,
            ["HEX", "DEC"],
            !m.hex,
            ["Hexadecimal input", "Decimal input"],
        );
        self.tool(
            SWAP,
            R(324, 51, 66, 27),
            Icon::Swap,
            "Swap",
            "Swap operands    Ctrl+W",
            true,
        );
        self.tool(
            CLEAR,
            R(393, 51, 63, 27),
            Icon::Clear,
            "Clear",
            "Clear both operands",
            true,
        );
        for i in 0..2 {
            let y = 84 + 34 * i;
            self.push(Node::new(
                LABEL + i as u16,
                R(15, y, 21, 29),
                K::Status,
                if i == 0 { "A" } else { "B" },
                F::MonoBig,
                C::Text,
            ));
            let valid = m.operand(i as usize).is_some();
            let n = self.field(
                A + i as u16,
                R(39, y, 382, 29),
                m.inputs[i as usize].clone(),
                F::MonoBig,
                valid,
                if m.hex {
                    "Hexadecimal · 0x prefix optional"
                } else {
                    "Decimal · signed or unsigned"
                },
            );
            self.push(if i == 1 && m.unary() {
                n.ink(C::Muted)
            } else {
                n
            });
            self.tool(
                OPEN_A + i as u16,
                R(426, y, 30, 28),
                Icon::Convert,
                "",
                if i == 0 {
                    "Open A in the converter"
                } else {
                    "Open B in the converter"
                },
                valid,
            );
        }
        let answer = m.output();
        let n = m.op().len() as i32 * 9;
        self.push(Node::new(
            OPCODE,
            R(15, 165, n + 1, 26),
            K::Status,
            m.op(),
            F::Header,
            C::Accent,
        ));
        self.block(R(24 + n, 170, 1, 17), C::Rule);
        let info = m.description();
        self.push(
            Node::new(
                SUMMARY,
                R(35 + n, 165, 250 - n, 26),
                K::Status,
                info.clone(),
                F::Label,
                C::Secondary,
            )
            .tip(info),
        );
        let ok = answer.value().is_some();
        self.tool(
            TO_A,
            R(285, 165, 39, 26),
            Icon::Arrow,
            "A",
            "Use result as operand A",
            ok,
        );
        self.tool(
            TO_B,
            R(325, 165, 39, 26),
            Icon::Arrow,
            "B",
            "Use result as operand B",
            ok,
        );
        self.block(R(371, 170, 1, 17), C::Rule);
        self.tool(
            CONVERT,
            R(377, 165, 79, 26),
            Icon::Convert,
            "Convert",
            "Open result in the converter",
            ok,
        );
        if let Some(x) = answer.value() {
            self.tool(
                COPY,
                R(426, 196, 30, 28),
                Icon::Copy,
                "",
                "Copy hexadecimal result    Ctrl+Shift+C",
                true,
            );
            let extra = answer.extra();
            let last = if let Some((name, _)) = extra {
                name.to_string()
            } else {
                ["ASCII · ", m.order()].concat()
            };
            for (i, (label, y, h)) in [
                ("Hex", 191, 38),
                ("Unsigned", 229, 19),
                ("Signed", 248, 19),
                ("Binary", 267, 38),
                (&last, 305, 20),
            ]
            .into_iter()
            .enumerate()
            {
                self.note(R(15, y, 81, h), label.to_owned());
                let mut tip = String::from("Click to copy");
                let text = match i {
                    0 => group(&m.fmt(0, x), 4),
                    3 => group(&m.fmt(3, x), 8),
                    4 => {
                        if let Some((_, v)) = extra {
                            m.fmt(0, v)
                        } else {
                            tip = [
                                if m.be { "Big" } else { "Little" },
                                " endian\n",
                                &m.fmt(6, x),
                                "\n",
                                &m.fmt(7, x),
                                "\n· = nonprinting byte    Click to copy escaped ASCII",
                            ]
                            .concat();
                            (0..m.width / 8)
                                .map(|i| {
                                    let byte =
                                        (x >> if m.be { m.width - 8 - 8 * i } else { 8 * i }) as u8;
                                    if (32..=126).contains(&byte) {
                                        byte as char
                                    } else {
                                        '·'
                                    }
                                })
                                .collect()
                        }
                    }
                    _ => m.fmt(i, x),
                };
                let font = match i {
                    0 => F::Result,
                    3 => F::Mono,
                    _ => F::Number,
                };
                self.push(
                    Node::new(
                        RESULT + i as u16,
                        R(97, y, 326, h),
                        K::Value,
                        text,
                        font,
                        if i == 0 { C::Accent } else { C::Text },
                    )
                    .tip(tip),
                )
            }
        } else {
            let err = if let Outcome::Error(s) = answer {
                s
            } else {
                "No set bit. The destination is undefined."
            };
            self.push(Node::new(
                ERROR,
                R(15, 199, 438, 113),
                K::Status,
                err,
                F::Title,
                C::Error,
            ));
        }
        self.status(m, answer);
        self.instructions(m);
    }
    fn status(&mut self, m: &Model, result: Outcome) {
        self.title(R(15, 341, 72, 23), "CPU flags");
        let x86flags = match result {
            Outcome::X86(r) => Some(r.flags),
            _ => None,
        };
        let nz = match result {
            Outcome::Arm(r) => Some(r),
            _ => None,
        };
        let count = if m.arm { 4 } else { 6 };
        if m.arm {
            let writes = match nz.map(|r| r.written) {
                None => "Unavailable",
                Some(0) => "Unchanged",
                Some(12) => "Writes NZ",
                Some(14) => "Writes NZC",
                _ => "Writes NZCV",
            };
            self.push(Node::new(
                STATUS,
                R(88, 341, 140, 23),
                K::Status,
                writes,
                F::Label,
                C::Muted,
            ));
            self.note(R(273, 341, 38, 23), "Input");
            for (i, c) in ["N", "Z", "C", "V"].iter().enumerate() {
                self.check(
                    NZCV + i as u16,
                    R(313 + i as i32 * 39, 341, 36, 23),
                    c,
                    m.nzcv & (8 >> i) != 0,
                    [
                        "Negative",
                        "Zero",
                        "Carry in. C = 1 means no incoming borrow for SBC.",
                        "Signed overflow",
                    ][i],
                );
            }
        } else {
            self.note(R(292, 341, 169, 23), "–  Unchanged      ?  Undefined")
        }
        for i in 0..count {
            let span = 442 / count;
            let (label, symbol, tip) = if m.arm {
                let bit = 8 >> i;
                let info = ["Negative", "Zero", "Carry", "Signed overflow"][i as usize];
                let note = if let Some(out) = nz {
                    if out.written & bit != 0 {
                        "updated"
                    } else {
                        "preserved from input"
                    }
                } else {
                    "unavailable"
                };
                (
                    ["N", "Z", "C", "V"][i as usize],
                    match nz {
                        Some(r) if r.nzcv & bit != 0 => "1",
                        Some(_) => "0",
                        None => "?",
                    },
                    [info, " · ", note].concat(),
                )
            } else {
                let symbol = match x86flags.map(|f| f[i as usize]) {
                    Some(Flag::Set) => "1",
                    Some(Flag::Clear) => "0",
                    Some(Flag::Undefined) => "?",
                    _ => "–",
                };
                (
                    ["CF", "PF", "AF", "ZF", "SF", "OF"][i as usize],
                    symbol,
                    [
                        "Carry or borrow",
                        "Even parity in the low byte",
                        "Carry or borrow at bit 4",
                        "Zero",
                        "Sign",
                        "Signed overflow",
                    ][i as usize]
                        .to_string(),
                )
            };
            let on = symbol == "1";
            self.push(
                Node::new(
                    FLAG + i as u16,
                    R(15 + 442 * i / count, 367, span - 4, 26),
                    K::Status,
                    [label, " ", symbol].concat(),
                    F::Key,
                    if on { C::Accent } else { C::Secondary },
                )
                .centered()
                .fill(if on { C::Tint } else { C::Key })
                .tip(tip),
            );
        }
        self.title(
            R(15, 401, 199, 21),
            if m.arm {
                "Conditional branches"
            } else {
                "Conditional jumps"
            },
        );
        let x = if m.arm { 332 } else { 255 };
        self.label(R(x, 401, 59, 21), "✓  Taken", F::Label, C::Accent);
        self.note(R(x + 63, 401, 70, 21), "×  Skipped");
        if !m.arm {
            self.note(R(390, 401, 75, 21), "?  Unknown")
        }
        let branches = x86::branches(x86flags.unwrap_or([Flag::Undefined; 6]));
        for i in 0..if m.arm { 14 } else { 16 } {
            let (take, prefix, name, tip) = if m.arm {
                (
                    nz.map(|r| arm::holds(i as u8, r.nzcv)),
                    if m.a32() { "B" } else { "B." },
                    CODES[i],
                    ARM_TIPS[i],
                )
            } else {
                (branches[i], "", JUMPS[i], JUMP_TIPS[i])
            };
            let yes = take == Some(true);
            let mark = match take {
                Some(true) => "✓",
                Some(false) => "×",
                None => "?",
            };
            self.push(
                Node::new(
                    JUMP + i as u16,
                    R(15 + i as i32 % 4 * 112, 424 + i as i32 / 4 * 19, 109, 19),
                    K::Status,
                    [mark, " ", prefix, name].concat(),
                    if yes { F::Small } else { F::Code },
                    if yes { C::Accent } else { C::Muted },
                )
                .tip(tip),
            );
        }
    }
    fn instructions(&mut self, m: &Model) {
        self.title(R(482, 50, 91, 27), "Instructions");
        if !m.arm {
            self.check(
                CF,
                R(if m.width == 32 { 625 } else { 681 }, 51, 53, 26),
                "CF in",
                m.carry,
                "Incoming carry or borrow",
            );
            if m.width == 32 {
                self.check(
                    AF,
                    R(681, 51, 53, 26),
                    "AF in",
                    m.aux,
                    "Incoming auxiliary carry or borrow for DAA and DAS",
                );
            }
        } else if m.width == 32 {
            self.note(
                R(575, 50, 62, 27),
                if m.a32() {
                    "R registers"
                } else {
                    "W registers"
                },
            );
            self.choice(
                R(638, 50, 88, 27),
                A32,
                ["A32", "A64"],
                !m.a32(),
                [
                    "ARM state · 32-bit R registers",
                    "AArch64 · 32-bit W registers",
                ],
            );
        } else {
            self.note(R(626, 50, 108, 27), "A64  ·  X registers")
        }
        let heads = if m.arm {
            [
                ("Arithmetic", 67),
                ("Logic and comparison", 139),
                ("Shifts and rotates", 110),
                ("Multiply and divide", 121),
                ("Bits and bytes", 91),
                ("Conditional select", 110),
            ]
        } else {
            [
                ("Arithmetic", 67),
                ("Logic, shifts and rotates", 153),
                ("Double shifts", 83),
                ("Bit operations", 87),
                if m.width == 32 {
                    ("Sign extension and decimal adjust", 220)
                } else {
                    ("Sign extension", 90)
                },
                ("", 0),
            ]
        };
        let mut y = 77;
        let mut id = OP;
        for (g, s) in m.groups().iter().enumerate() {
            let (title, len) = heads[g];
            let height = if m.arm {
                if m.a32() {
                    28
                } else if g == 5 {
                    29
                } else {
                    23
                }
            } else if g == 0 {
                21
            } else if g == 5 {
                0
            } else {
                24
            };
            if height > 0 {
                self.label(R(482, y, len, height), title, F::Strong, C::Muted);
                let end = if m.arm && g == 5 { 657 } else { 728 };
                self.block(R(482 + len, y + height / 2, end - 482 - len, 1), C::Rule);
                if m.arm && g == 5 {
                    self.combo(COND,R(665,y+3,61,23),CODES[m.condition as usize],"Select A if the input flags meet this condition. Otherwise use the B operation.")
                }
                y += height;
            }
            let cols = if !m.arm && g == 5 { 2 } else { 4 };
            let mut k = 0;
            for op in s.split(' ') {
                let row = k / cols;
                let col = k % cols;
                let x = 480 + 249 * col / cols + 2;
                self.push(
                    Node::new(
                        id,
                        R(
                            x,
                            y + 1 + 25 * row,
                            249 * (col + 1) / cols + 480 - x - 2,
                            23,
                        ),
                        K::Key,
                        op,
                        F::Key,
                        C::Text,
                    )
                    .centered()
                    .active(op == m.op())
                    .tip(m.hint(op)),
                );
                id += 1;
                k += 1;
            }
            if !m.arm && g == 2 {
                self.note(R(615, y, 38, 25), "Count");
                let field = self.field(
                    COUNT,
                    R(653, y + 1, 74, 23),
                    m.count.clone(),
                    F::Mono,
                    m.count_value().is_some(),
                    "Decimal count for SHLD and SHRD",
                );
                self.push(field.enabled(m.double_shift()));
                y += 1;
            }
            y += 25 * ((k + cols - 1) / cols);
        }
    }
    fn converter(&mut self, m: &Model) {
        let valid = m.invalid.is_none();
        self.title(R(15, 48, 108, 32), "Representations");
        self.note(R(125, 48, 280, 32), "Edit any value to convert");
        self.tool(
            SEND_A,
            R(478, 51, 88, 26),
            Icon::Arrow,
            "Send to A",
            "Use this value as A in the calculator",
            valid,
        );
        self.tool(
            SEND_B,
            R(566, 51, 87, 26),
            Icon::Arrow,
            "Send to B",
            "Use this value as B in the calculator",
            valid,
        );
        self.block(R(658, 55, 1, 17), C::Rule);
        self.tool(
            RESET,
            R(664, 51, 64, 26),
            Icon::Clear,
            "Clear",
            "Clear converted value",
            true,
        );
        for i in 0..8usize {
            let y = 83 + i as i32 * 30;
            let label = match i {
                5 => if m.width == 64 { "Double" } else { "Float" }.to_owned(),
                6 => ["Bytes · ", m.order()].concat(),
                7 => ["ASCII · ", m.order()].concat(),
                _ => ["Hex", "Unsigned", "Signed", "Binary", "Base"][i].to_owned(),
            };
            self.push(Node::new(
                LABEL + i as u16,
                R(15, y, if i == 4 { 32 } else { 100 }, 27),
                K::Status,
                label.clone(),
                F::Body,
                C::Muted,
            ));
            if i == 4 {
                self.combo(
                    BASE,
                    R(49, y + 1, 52, 24),
                    m.radix.to_string(),
                    "Custom radix",
                )
            }
            let field = self.field(
                FIELD + i as u16,
                R(119, y, 573, 27),
                m.field(i),
                match i {
                    0 => F::Header,
                    3 | 4 => F::Mono,
                    _ => F::Number,
                },
                m.invalid != Some(i),
                values::guidance(i, m.width, m.be),
            );
            self.push(field.ink(if !valid {
                C::Muted
            } else if i == 0 {
                C::Accent
            } else {
                C::Text
            }));
            self.tool(
                ROW_COPY + i as u16,
                R(698, y, 30, 27),
                Icon::Copy,
                "",
                ["Copy ", &label].concat(),
                valid,
            )
        }
        self.block(R(0, 332, 740, 1), C::Rule);
        self.block(R(0, 333, 740, 173), C::Palette);
        self.title(R(15, 339, 90, 23), "Bit editor");
        let status = match m.invalid {
            Some(i) => values::guidance(i, m.width, m.be) + "  Esc to restore.",
            None => [
                m.word().count_ones().to_string().as_str(),
                " of ",
                &m.width.to_string(),
                " bits set",
            ]
            .concat(),
        };
        self.push(
            Node::new(
                STATUS,
                if valid {
                    R(622, 339, 105, 23)
                } else {
                    R(107, 339, 618, 23)
                },
                K::Status,
                status.clone(),
                F::Label,
                if valid { C::Muted } else { C::Error },
            )
            .tip(status),
        );
        for index in 0..m.width as i32 / 8 {
            let byte = m.width as i32 / 8 - 1 - index;
            let cols = m.width as i32 / 16;
            let x = 15 + index % cols * 720 / cols;
            let y = 364 + index / cols * 49;
            let span = 720 / cols - 10;
            self.note(
                R(x + 2, y, 79, 18),
                [
                    (byte * 8 + 7).to_string().as_str(),
                    " – ",
                    &(byte * 8).to_string(),
                ]
                .concat(),
            );
            self.label(
                R(x + span - 18, y, 18, 18),
                values::base_text((m.word() >> (8 * byte)) & 255, 16, 2),
                F::Key,
                C::Accent,
            );
            for j in 0..8 {
                let bit = byte * 8 + 7 - j;
                let on = (m.word() >> bit) & 1 != 0;
                let left = x + span * j / 8 + 2;
                self.push(
                    Node::new(
                        BIT + bit as u16,
                        R(left, y + 21, x + span * (j + 1) / 8 - 2 - left, 24),
                        K::Key,
                        if on { "1" } else { "0" },
                        F::Key,
                        C::Muted,
                    )
                    .centered()
                    .active(on)
                    .enabled(valid)
                    .tip(
                        [
                            "Toggle bit ",
                            &bit.to_string(),
                            "   ·   ",
                            &values::base_text(1u64 << bit, 16, 1),
                        ]
                        .concat(),
                    ),
                );
            }
        }
        for (i, &key) in ACTIONS.iter().enumerate() {
            let left = 15 + i as i32 * 714 / 10;
            let tip = match i {
                5 => "Flip every bit".to_string(),
                6 => "Reverse the byte order".into(),
                7 => "Reverse the bit order".into(),
                8 => "Decrement".into(),
                9 => "Increment".into(),
                _ => [key, " by one bit"].concat(),
            };
            self.push(
                Node::new(
                    TRANSFORM + i as u16,
                    R(left, 469, 68, 26),
                    K::Key,
                    key,
                    if i == 7 { F::Small } else { F::Key },
                    C::Text,
                )
                .centered()
                .tip(tip)
                .enabled(valid),
            )
        }
    }
}
pub fn group(s: &str, n: usize) -> String {
    let mut out = String::with_capacity(s.len() + s.len() / n);
    for (i, c) in s.chars().enumerate() {
        if i != 0 && i % n == 0 {
            out.push(if i == 32 { '\n' } else { ' ' });
        }
        out.push(c);
    }
    out
}
const JUMPS: [&str; 16] = [
    "JE / JZ",
    "JNE / JNZ",
    "JB / JC",
    "JAE / JNC",
    "JBE",
    "JA",
    "JL",
    "JGE",
    "JLE",
    "JG",
    "JO",
    "JNO",
    "JS",
    "JNS",
    "JP / JPE",
    "JNP / JPO",
];
const JUMP_TIPS: [&str; 16] = [
    "Equal · ZF",
    "Not equal · !ZF",
    "Unsigned below · CF",
    "Unsigned at least · !CF",
    "Unsigned at most · CF or ZF",
    "Unsigned above · !CF and !ZF",
    "Signed less · SF ≠ OF",
    "Signed at least · SF = OF",
    "Signed at most · ZF or SF ≠ OF",
    "Signed greater · !ZF and SF = OF",
    "Overflow · OF",
    "No overflow · !OF",
    "Negative · SF",
    "Nonnegative · !SF",
    "Parity even · PF",
    "Parity odd · !PF",
];
const ARM_TIPS: [&str; 14] = [
    "Equal · Z = 1",
    "Not equal · Z = 0",
    "Carry set or unsigned higher or same (HS) · C = 1",
    "Carry clear or unsigned lower (LO) · C = 0",
    "Negative · N = 1",
    "Positive or zero · N = 0",
    "Signed overflow · V = 1",
    "No signed overflow · V = 0",
    "Unsigned higher · C = 1 and Z = 0",
    "Unsigned lower or same · C = 0 or Z = 1",
    "Signed greater than or equal · N = V",
    "Signed less than · N ≠ V",
    "Signed greater than · Z = 0 and N = V",
    "Signed less than or equal · Z = 1 or N ≠ V",
];

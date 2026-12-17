//! Validate the shared calculator scene before any native controls are created.
use asm_calculator::{
    arm,
    model::{id::*, Effect, Model, Outcome, ACTIONS},
    view::{Icon, Ink, Kind, Node, Rect, Scene, HEIGHT, WIDTH},
    x86::{self, Flag},
};
use std::collections::HashSet;

const MODES: [(u16, u16, bool); 5] = [
    (X86, W32, false),
    (X86, W64, false),
    (ARM, W32, true),
    (ARM, W32, false),
    (ARM, W64, false),
];
const CONDITIONS: [&str; 14] = [
    "EQ", "NE", "CS", "CC", "MI", "PL", "VS", "VC", "HI", "LS", "GE", "LT", "GT", "LE",
];

fn mode(isa: u16, width: u16, a32: bool) -> Model {
    let mut m = Model::default();
    m.act(isa);
    m.act(width);
    if a32 {
        m.act(A32);
    }
    m
}

fn node(scene: &Scene, id: u16) -> &Node {
    scene.get(id).unwrap_or_else(|| panic!("Missing node {id}"))
}

fn selected(scene: &Scene, id: u16, expected: bool) {
    let n = node(scene, id);
    assert_eq!(n.active, expected, "Selection of {} ({id})", n.name());
}

// Find an instruction by the label a user sees and dispatch the associated ID.
fn select(m: &mut Model, op: &str) {
    let s = Scene::new(m, "");
    let button = s
        .nodes
        .iter()
        .find(|n| n.kind == Kind::Key && n.text == op)
        .unwrap();
    assert!(button.enabled);
    m.act(button.id);
    assert_eq!(m.op(), op);
}

fn check_layout(s: &Scene) {
    let mut ids = HashSet::new();
    for (index, n) in s.nodes.iter().enumerate() {
        let Rect(x, y, w, h) = n.rect;
        assert!(
            w > 0 && h > 0 && x >= 0 && y >= 0 && x + w <= WIDTH && y + h <= HEIGHT,
            "Outside {WIDTH}×{HEIGHT}: {n:?}"
        );
        if n.id == 0 {
            assert!(
                matches!(n.kind, Kind::Block | Kind::Text),
                "Missing control ID: {n:?}"
            );
        } else {
            assert!(ids.insert(n.id), "Duplicate ID: {n:?}");
            if n.kind != Kind::Edit {
                assert!(
                    !n.name().trim().is_empty(),
                    "Missing accessible label: {n:?}"
                );
            }
        }
        // Rectangles used for the background, inset frames and rules sit under
        // other nodes. All labels, status readouts and actual controls must fit.
        if n.kind == Kind::Block {
            continue;
        }
        for other in &s.nodes[..index] {
            if other.kind == Kind::Block {
                continue;
            }
            let Rect(a, b, c, d) = other.rect;
            assert!(
                x + w <= a || a + c <= x || y + h <= b || b + d <= y,
                "Overlapping content: {:?} {:?} and {:?} {:?}",
                other.name(),
                other.rect,
                n.name(),
                n.rect
            );
        }
    }
}

#[test]
fn all_modes_fit_the_same_window_without_overlapping_controls() {
    assert_eq!((WIDTH, HEIGHT), (740, 506));
    for (isa, width, a32) in MODES {
        for light in [false, true] {
            let mut m = mode(isa, width, a32);
            if light {
                for id in [THEME, PIN, DEC, BE] {
                    m.act(id);
                }
            }
            for tab in [CALC, CONV] {
                m.act(tab);
                let s = Scene::new(&m, if light { "Copied" } else { "" });
                check_layout(&s);
                for id in [CALC, CONV, X86, ARM, W32, W64, LE, BE, PIN] {
                    selected(
                        &s,
                        id,
                        id == tab
                            || id == isa
                            || id == width
                            || (id == PIN && light)
                            || (id == BE && light)
                            || (id == LE && !light),
                    );
                }
                assert_eq!(
                    node(&s, THEME).icon,
                    if light { Icon::Moon } else { Icon::Sun }
                );
                assert_eq!(node(&s, PIN).icon, Icon::Pin);
                assert_eq!(node(&s, HELP).icon, Icon::Help);
                if light {
                    assert!(s.nodes.iter().any(|n| n.text == "Copied"));
                }
                let calc = tab == CALC;
                for id in [
                    A, B, HEX, DEC, SWAP, CLEAR, OPEN_A, OPEN_B, OPCODE, SUMMARY, RESULT, OP, TO_A,
                    TO_B, CONVERT,
                ] {
                    assert_eq!(s.get(id).is_some(), calc, "Calculator {id}");
                }
                for id in [FIELD, ROW_COPY, BASE, BIT, TRANSFORM, SEND_A, SEND_B, RESET] {
                    assert_eq!(s.get(id).is_some(), !calc, "Converter {id}");
                }
                assert_eq!(s.get(COUNT).is_some(), calc && isa == X86);
                assert_eq!(s.get(CF).is_some(), calc && isa == X86);
                assert_eq!(s.get(AF).is_some(), calc && isa == X86 && width == W32);
                assert_eq!(s.get(NZCV).is_some(), calc && isa == ARM);
                assert_eq!(s.get(COND).is_some(), calc && isa == ARM && !a32);
                assert_eq!(s.get(A32).is_some(), calc && isa == ARM && width == W32);
                assert_eq!(s.get(A64).is_some(), calc && isa == ARM && width == W32);
                if calc {
                    selected(&s, HEX, !light);
                    selected(&s, DEC, light);
                    if isa == ARM && width == W32 {
                        selected(&s, A32, a32);
                        selected(&s, A64, !a32);
                    }
                }
            }
        }
    }
}

fn check_flag(s: &Scene, index: usize, name: &str, value: &str) {
    let n = node(s, FLAG + index as u16);
    assert_eq!(n.kind, Kind::Status);
    assert_eq!(n.text, format!("{name} {value}"));
    assert_eq!(n.ink == Ink::Accent, value == "1");
    assert_eq!(n.fill == Some(Ink::Tint), value == "1");
    assert!(!n.tip.is_empty());
}

fn check_jump(s: &Scene, index: usize, name: &str, take: Option<bool>) {
    let n = node(s, JUMP + index as u16);
    let mark = match take {
        Some(true) => '✓',
        Some(false) => '×',
        None => '?',
    };
    assert_eq!(n.text, format!("{mark} {name}"));
    assert_eq!(n.ink == Ink::Accent, take == Some(true));
    assert!(!n.tip.is_empty());
}

fn check_x86_status(s: &Scene, flags: [Flag; 6]) {
    let names = ["CF", "PF", "AF", "ZF", "SF", "OF"];
    for (i, f) in flags.iter().enumerate() {
        let mark = match f {
            Flag::Set => "1",
            Flag::Clear => "0",
            Flag::Kept => "–",
            Flag::Undefined => "?",
        };
        check_flag(s, i, names[i], mark);
    }
    let jumps = [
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
    for (i, take) in x86::branches(flags).into_iter().enumerate() {
        check_jump(s, i, jumps[i], take);
    }
}

fn check_arm_status(s: &Scene, a32: bool, input: u8, out: arm::Answer) {
    let mut written = String::new();
    for (i, name) in ["N", "Z", "C", "V"].iter().enumerate() {
        let bit = 8 >> i;
        selected(s, NZCV + i as u16, input & bit != 0);
        assert_eq!(node(s, NZCV + i as u16).text, *name);
        check_flag(s, i, name, if out.nzcv & bit != 0 { "1" } else { "0" });
        let tip = &node(s, FLAG + i as u16).tip;
        if out.written & bit != 0 {
            written.push_str(name);
            assert!(tip.contains("updated"));
        } else {
            assert!(tip.contains("preserved"));
        }
    }
    assert_eq!(
        node(s, STATUS).text,
        if written.is_empty() {
            "Unchanged".to_owned()
        } else {
            format!("Writes {written}")
        }
    );
    assert!(s.get(FLAG + 4).is_none() && s.get(JUMP + 14).is_none());
    let prefix = if a32 { "B" } else { "B." };
    for (i, code) in CONDITIONS.iter().enumerate() {
        check_jump(
            s,
            i,
            &format!("{prefix}{code}"),
            Some(arm::holds(i as u8, out.nzcv)),
        );
    }
}

fn check_result(s: &Scene, m: &Model) {
    let x = m.output().value().unwrap();
    let hex = format!("{x:0width$X}", width = m.width as usize / 4);
    let binary = format!("{x:0width$b}", width = m.width as usize);
    let signed = if m.width == 32 {
        i64::from(x as i32)
    } else {
        x as i64
    };
    let digits = |id| node(s, id).text.split_whitespace().collect::<String>();
    assert_eq!(digits(RESULT), hex);
    assert_eq!(node(s, RESULT + 1).text, x.to_string());
    assert_eq!(node(s, RESULT + 2).text, signed.to_string());
    assert_eq!(digits(RESULT + 3), binary);
    assert_eq!(
        node(s, RESULT + 3).text.lines().count(),
        m.width as usize / 32
    );
    for line in node(s, RESULT + 3).text.lines() {
        assert_eq!(line.len(), 35);
        assert!(line.split(' ').all(|byte| byte.len() == 8));
    }
    if let Some((label, extra)) = m.output().extra() {
        assert!(s.nodes.iter().any(|n| n.text == label));
        assert_eq!(
            node(s, EXTRA).text,
            format!("{extra:0width$X}", width = m.width as usize / 4)
        );
    }
    assert!(s.get(ERROR).is_none());
    for id in [TO_A, TO_B, COPY, CONVERT] {
        assert!(node(s, id).enabled);
    }
}

#[test]
fn every_instruction_selects_the_right_result_flags_and_branches() {
    for (isa, width, a32) in MODES {
        let mut m = mode(isa, width, a32);
        m.edit(
            A,
            if width == W32 {
                "80000017"
            } else {
                "8000000000000017"
            }
            .into(),
        );
        m.edit(B, "5".into());
        m.edit(COUNT, "2".into());
        let initial = Scene::new(&m, "");
        let commands: Vec<_> = initial
            .nodes
            .iter()
            .filter(|n| n.kind == Kind::Key)
            .collect();
        assert_eq!(commands.len(), 44);
        assert_eq!(
            commands
                .iter()
                .map(|n| n.text.as_ref())
                .collect::<HashSet<_>>()
                .len(),
            44
        );
        for (i, button) in commands.iter().enumerate() {
            assert_eq!(button.id, OP + i as u16);
            m.act(button.id);
            assert_eq!(m.op(), button.text);
            for input in 0..if m.arm {
                16
            } else if width == W32 {
                4
            } else {
                2
            } {
                if m.arm {
                    for n in 0..4 {
                        if (m.nzcv ^ input) & (8 >> n) != 0 {
                            m.act(NZCV + n);
                        }
                    }
                } else {
                    if m.carry != (input & 1 != 0) {
                        m.act(CF);
                    }
                    if m.aux != (input & 2 != 0) {
                        m.act(AF);
                    }
                }
                let selects = m.arm && m.op().starts_with("CS");
                for cc in 0..if selects { 14 } else { 1 } {
                    m.choose(COND, cc);
                    let s = Scene::new(&m, "");
                    if input == 0 && cc == 0 {
                        check_layout(&s);
                    }
                    assert_eq!(node(&s, OPCODE).text, m.op());
                    assert_eq!(node(&s, SUMMARY).text, m.description());
                    let active: Vec<_> = s
                        .nodes
                        .iter()
                        .filter(|n| n.kind == Kind::Key && n.active)
                        .collect();
                    assert_eq!(active.len(), 1);
                    assert_eq!(active[0].id, button.id);
                    assert_eq!(active[0].tip, m.hint(m.op()));
                    assert_eq!(node(&s, B).ink == Ink::Muted, m.unary());
                    check_result(&s, &m);
                    match m.output() {
                        Outcome::X86(answer) => {
                            selected(&s, CF, input & 1 != 0);
                            if width == W32 {
                                selected(&s, AF, input & 2 != 0);
                            }
                            assert_eq!(node(&s, COUNT).enabled, m.double_shift());
                            check_x86_status(&s, answer.flags);
                        }
                        Outcome::Arm(answer) => {
                            if !a32 {
                                assert_eq!(node(&s, COND).text, CONDITIONS[cc as usize]);
                                if selects {
                                    assert!(node(&s, SUMMARY)
                                        .text
                                        .starts_with(CONDITIONS[cc as usize]));
                                }
                            }
                            check_arm_status(&s, a32, input, answer);
                        }
                        Outcome::Error(e) => panic!("Unexpected error for {}: {e}", m.op()),
                    }
                }
            }
        }
    }
}

fn no_result(m: &Model) -> Scene {
    let s = Scene::new(m, "");
    check_layout(&s);
    assert_eq!(node(&s, ERROR).ink, Ink::Error);
    for id in RESULT..=EXTRA {
        assert!(s.get(id).is_none());
    }
    assert!(s.get(COPY).is_none());
    for id in [TO_A, TO_B, CONVERT] {
        assert!(!node(&s, id).enabled);
    }
    s
}

#[test]
fn invalid_operands_division_and_empty_scans_hide_the_result() {
    for (isa, width, a32) in MODES {
        let mut m = mode(isa, width, a32);
        for (edit, open) in [(A, OPEN_A), (B, OPEN_B)] {
            m.edit(edit, "?".into());
            let s = no_result(&m);
            assert!(node(&s, edit).invalid);
            assert!(!node(&s, open).enabled);
            if m.arm {
                assert_eq!(node(&s, STATUS).text, "Unavailable");
                for id in FLAG..FLAG + 4 {
                    assert!(node(&s, id).text.ends_with('?'));
                }
            }
            for id in JUMP..JUMP + if m.arm { 14 } else { 16 } {
                assert!(node(&s, id).text.starts_with('?'));
            }
            m.edit(edit, "1".into());
            check_result(&Scene::new(&m, ""), &m);
        }
        if !m.arm {
            select(&mut m, "SHLD");
            m.edit(COUNT, "-".into());
            assert!(node(&no_result(&m), COUNT).invalid);
            m.act(CLEAR);
            select(&mut m, "DIV");
            assert!(node(&no_result(&m), ERROR).text.contains("zero"));
            for op in ["BSF", "BSR"] {
                select(&mut m, op);
                let s = no_result(&m);
                assert_eq!(node(&s, FLAG + 3).text, "ZF 1");
                check_jump(&s, 0, "JE / JZ", Some(true));
                check_jump(&s, 2, "JB / JC", None);
            }
        }
    }
}

fn check_bits(s: &Scene, m: &Model) {
    let buttons: Vec<_> = s
        .nodes
        .iter()
        .filter(|n| (BIT..=LAST_BIT).contains(&n.id))
        .collect();
    assert_eq!(buttons.len(), m.width as usize);
    let mut order = buttons;
    order.sort_by_key(|n| (n.rect.1, n.rect.0));
    let mut bits = String::new();
    for (i, n) in order.iter().enumerate() {
        let bit = m.width - 1 - i as u32;
        assert_eq!(n.id, BIT + bit as u16);
        assert_eq!(n.active, m.word() & (1 << bit) != 0);
        assert_eq!(n.text, if n.active { "1" } else { "0" });
        assert!(n.tip.starts_with(&format!("Toggle bit {bit} ")));
        bits.push_str(&n.text);
    }
    assert_eq!(
        bits,
        format!("{:0width$b}", m.word(), width = m.width as usize)
    );
    assert_eq!(node(s, FIELD + 3).text, bits);
    let bytes: String = s
        .nodes
        .iter()
        .filter(|n| n.kind == Kind::Text && n.ink == Ink::Accent && n.rect.1 >= 360)
        .map(|n| n.text.as_ref())
        .collect();
    assert_eq!(bytes, node(s, FIELD).text);
    assert_eq!(
        node(s, STATUS).text,
        format!("{} of {} bits set", m.word().count_ones(), m.width)
    );
}

#[test]
fn converter_rows_byte_order_and_all_bit_commands_follow_the_word() {
    for (isa, width, a32) in MODES {
        let mut m = mode(isa, width, a32);
        m.edit(A, "63".into());
        m.edit(B, "1".into());
        let dots = "·".repeat((m.width / 8 - 1) as usize);
        for be in [false, true] {
            m.act(if be { BE } else { LE });
            let s = Scene::new(&m, "");
            let ascii = node(&s, EXTRA);
            assert_eq!(
                ascii.text,
                if be {
                    format!("{dots}d")
                } else {
                    format!("d{dots}")
                }
            );
            let Effect::Copy(escaped) = m.act(EXTRA) else {
                panic!("ASCII copy")
            };
            assert!(ascii.tip.contains(&escaped));
            m.act(CONVERT);
            let s = Scene::new(&m, "");
            check_bits(&s, &m);
            assert_eq!(node(&s, FIELD + 7).text, escaped);
            assert!(ascii.tip.contains(node(&s, FIELD + 6).text.as_ref()));
            assert_eq!(
                node(&s, LABEL + 5).text,
                if width == W32 { "Float" } else { "Double" }
            );
            for (i, label) in [(6, "Bytes"), (7, "ASCII")] {
                assert_eq!(node(&s, LABEL + i).text, format!("{label} · {}", m.order()));
            }
            for i in 0..8 {
                let field = node(&s, FIELD + i);
                let copy = node(&s, ROW_COPY + i);
                assert_eq!(field.kind, Kind::Edit);
                assert!(!field.invalid && field.enabled);
                assert_eq!(copy.icon, Icon::Copy);
                assert_eq!(copy.tip, format!("Copy {}", node(&s, LABEL + i).text));
                assert_eq!(m.act(copy.id), Effect::Copy(field.text.to_string()));
            }
            for radix in 2..=36 {
                m.choose(BASE, radix - 2);
                let current = Scene::new(&m, "");
                assert_eq!(node(&current, BASE).text, radix.to_string());
                assert_eq!(
                    u64::from_str_radix(&node(&current, FIELD + 4).text, radix),
                    Ok(100)
                );
            }
            m.act(RESET);
            for bit in 0..m.width as u16 {
                m.act(BIT + bit);
                check_bits(&Scene::new(&m, ""), &m);
            }
            for (i, name) in ACTIONS.iter().enumerate() {
                let current = Scene::new(&m, "");
                let key = node(&current, TRANSFORM + i as u16);
                assert_eq!(key.text, *name);
                assert!(key.enabled && !key.tip.is_empty());
                m.act(key.id);
                check_bits(&Scene::new(&m, ""), &m);
            }
            m.act(CALC);
        }
    }
}

#[test]
fn invalid_converter_input_and_recovery_switch_all_dependent_controls() {
    for (isa, width, a32) in MODES {
        let mut m = mode(isa, width, a32);
        m.act(CONV);
        for (i, bad) in ["G", "-1", "+", "2", "9", "-", "F", r"\x"]
            .iter()
            .enumerate()
        {
            m.edit(FIELD + i as u16, (*bad).to_owned());
            let s = Scene::new(&m, "");
            check_layout(&s);
            assert_eq!(node(&s, FIELD + i as u16).text, *bad);
            for id in FIELD..=LAST_FIELD {
                assert_eq!(node(&s, id).invalid, id == FIELD + i as u16);
            }
            let status = node(&s, STATUS);
            assert_eq!(status.ink, Ink::Error);
            assert!(status.text.contains("Esc"));
            assert!(node(&s, RESET).enabled);
            m.normalize_field(true);
            let restored = Scene::new(&m, "");
            check_bits(&restored, &m);
            for id in [SEND_A, SEND_B]
                .into_iter()
                .chain(ROW_COPY..=LAST_COPY)
                .chain(BIT..BIT + m.width as u16)
                .chain(TRANSFORM..=LAST_TRANSFORM)
            {
                assert!(!node(&s, id).enabled);
                assert!(node(&restored, id).enabled);
            }
        }
    }
}

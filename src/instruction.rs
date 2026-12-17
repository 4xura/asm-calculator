//! Small read-only catalog shared by the instruction palettes.

pub(crate) struct Instruction {
    // Fixed-width keys keep the entire mnemonic inline with the operand count.
    key: [u8; 6],
    operands: u8,
    hint: &'static str,
}

const fn key(code: &str) -> [u8; 6] {
    let mut out = [0; 6];
    let bytes = code.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        out[i] = bytes[i];
        i += 1;
    }
    out
}

pub(crate) const fn op(code: &str, operands: u8, hint: &'static str) -> Instruction {
    Instruction {
        key: key(code),
        operands,
        hint,
    }
}

pub(crate) fn info(table: &[Instruction], code: &str, missing: &'static str) -> (u8, &'static str) {
    if code.len() <= 6 && !code.as_bytes().contains(&0) {
        let name = key(code);
        if let Ok(index) = table.binary_search_by_key(&name, |row| row.key) {
            let row = &table[index];
            return (row.operands, row.hint);
        }
    }
    (0, missing)
}

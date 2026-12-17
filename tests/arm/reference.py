"""Independent arithmetic vectors for the ARM calculator.

Each sample executes one fixed register-form instruction on a Unicorn CPU.
No input text is treated as an instruction. Keystone assembles the small
catalog below once per mode. The only argument is a destination TSV path.
"""
import random
import sys
from pathlib import Path

try:
    import keystone as ks
    import unicorn as uc
    from unicorn import arm_const as arm, arm64_const as a64
except ImportError as exc:
    sys.exit(f"{exc}. The optional ARM comparison needs unicorn and keystone-engine.")


CONDITIONS = "EQ NE CS CC MI PL VS VC HI LS GE LT GT LE".split()
SELECT = {"CSEL", "CSINC", "CSINV", "CSNEG"}
UNARY = {"NEG", "NEGS", "NGC", "NGCS", "MVN", "CLZ", "CLS", "RBIT", "REV",
         "REV16", "REV32", "REVSH", "SXTB", "SXTH", "UXTB"}
COMPARE = {"CMP": "SUB", "CMN": "ADD", "TST": "AND", "TEQ": "EOR"}
SHIFT = {"LSL", "LSR", "ASR", "ROR", "LSLS", "LSRS", "ASRS", "RORS"}
A32_OPS = (
    "ADD ADDS ADC ADCS SUB SUBS SBC SBCS RSB RSBS RSC RSCS "
    "AND ANDS ORR ORRS EOR EORS BIC BICS CMP CMN TST TEQ "
    "LSL LSLS LSR LSRS ASR ASRS ROR RORS MUL MULS UDIV SDIV "
    "CLZ RBIT REV REV16 REVSH SXTB SXTH MVN"
).split()
A64_OPS = (
    "ADD ADDS ADC ADCS SUB SUBS SBC SBCS NEG NEGS NGC NGCS "
    "AND ANDS ORR EOR BIC BICS ORN EON CMP CMN TST MVN "
    "LSL LSR ASR ROR MUL MNEG UDIV SDIV CLZ CLS RBIT REV REV16 "
    "SXTB SXTH CSEL CSINC CSINV CSNEG"
).split()


def writes(op, a32, b):
    """The UI labels unchanged flags separately from updated flags.

    This is a fixed semantic expectation, not inferred by comparing two
    NZCV values. A flag can be updated to the very same bit it had before.
    """
    if op in {"ADDS", "ADCS", "SUBS", "SBCS", "NEGS", "NGCS",
              "RSBS", "RSCS", "CMP", "CMN"}:
        return 15
    if op in {"ANDS", "BICS", "ORRS", "EORS", "TST", "TEQ"}:
        return 12 if a32 else 15
    if op == "MULS":
        return 12
    if op in {"LSLS", "LSRS", "ASRS", "RORS"}:
        return 14 if b & 255 else 12
    return 0


def expression(op, mode, condition):
    prefix = {"A32": "r", "W32": "w", "X64": "x"}[mode]
    dest, first, second = (prefix + str(i) for i in range(3))
    if op == "PRED":
        # A32 conditionally writes 1 to a pre-cleared destination.
        if mode == "A32":
            return "mov" + CONDITIONS[condition].lower() + " r0, #1"
        return "cset " + dest + ", " + CONDITIONS[condition].lower()
    if op in COMPARE:
        args = [first, second]
    elif op in UNARY:
        source = "w1" if mode == "X64" and op in {"SXTB", "SXTH"} else first
        args = [dest, source]
    else:
        args = [dest, first, second]
        if op in SELECT:
            args.append(CONDITIONS[condition].lower())
    return op.lower() + " " + ", ".join(args)


def instruction_list(mode):
    if mode == "A32":
        return A32_OPS
    return A64_OPS + ["UXTB" if mode == "W32" else "REV32"]


def conditions(op):
    return range(14) if op in SELECT or op == "PRED" else range(1)


class Reference:
    def __init__(self, mode):
        if mode == "A32":
            self.cpu = uc.Uc(uc.UC_ARCH_ARM, uc.UC_MODE_ARM)
            self.cpu.ctl_set_cpu_model(arm.UC_CPU_ARM_CORTEX_A15)
            self.regs = arm.UC_ARM_REG_R0, arm.UC_ARM_REG_R1, arm.UC_ARM_REG_R2
            self.flags = arm.UC_ARM_REG_APSR_NZCV
            assembler = ks.Ks(ks.KS_ARCH_ARM, ks.KS_MODE_ARM)
            directive = ".cpu cortex-a15\n"  # A32 hardware division
        else:
            self.cpu = uc.Uc(uc.UC_ARCH_ARM64, uc.UC_MODE_ARM)
            self.cpu.ctl_set_cpu_model(a64.UC_CPU_ARM64_A57)
            # Read X0 even after W instructions to verify zero extension.
            self.regs = a64.UC_ARM64_REG_X0, a64.UC_ARM64_REG_X1, a64.UC_ARM64_REG_X2
            self.flags = a64.UC_ARM64_REG_NZCV
            assembler = ks.Ks(ks.KS_ARCH_ARM64, ks.KS_MODE_LITTLE_ENDIAN)
            directive = ""
        self.address = {}
        base = 0x1000
        page = bytearray()
        for op in instruction_list(mode) + ["PRED"]:
            for cond in conditions(op):
                source = expression(op, mode, cond)
                encoded, _ = assembler.asm(directive + source, as_bytes=True)
                if not encoded or len(encoded) != 4:
                    raise ValueError(f"Expected one four-byte instruction for {source}")
                self.address[op, cond] = base + len(page)
                page.extend(encoded)
        self.cpu.mem_map(base, 4096, uc.UC_PROT_READ | uc.UC_PROT_EXEC)
        self.cpu.mem_write(base, bytes(page))

    def sample(self, op, cond, a, b, nzcv):
        cpu = self.cpu
        dst, first, second = self.regs
        cpu.reg_write(dst, 0)
        cpu.reg_write(first, a)
        cpu.reg_write(second, b)
        cpu.reg_write(self.flags, nzcv << 28)
        start = self.address[op, cond]
        cpu.emu_start(start, start + 4, count=1)
        flags = (cpu.reg_read(self.flags) >> 28) & 15
        if op in COMPARE:
            # Compare/test discard the destination. Evaluate the matching
            # non-flag-setting operation separately for the preview value.
            temp = self.address[COMPARE[op], 0]
            cpu.emu_start(temp, temp + 4, count=1)
        return cpu.reg_read(dst), flags


def samples(op, width, rng):
    high = 1 << (width - 1)
    mask = (high << 1) - 1
    edges = [0, 1, 2, 7, 8, 15, 16, 31, 32, 33, 63, 64, 65, 127, 128, 255, 256, 257,
             0x7fff, 0x8000, 0xffff, 0x0123456789abcdef & mask,
             0xaaaaaaaaaaaaaaaa & mask, 0x5555555555555555 & mask,
             high - 1, high, high + 1, mask - 1, mask]
    if op == "PRED":
        for flags in range(16):
            yield 0, 0, flags
        return
    if op in SELECT:
        for flags in range(16):
            for a, b in [(0, 1), (1, 0), (mask, high), (high, mask),
                         (mask - 1, 1), (high, high - 1)]:
                yield a, b, flags
    elif op in UNARY:
        for a in edges + [1 << i for i in range(width)]:
            for flags in range(16):
                yield a, 0, flags
    else:
        for i, a in enumerate(edges):
            for j, b in enumerate(edges):
                flags = (i * 5 + j) & 15
                yield a, b, flags
                yield a, b, flags ^ 2  # vary only C for the same operands
    if op in SHIFT:
        # Check every low byte, including 0, width, width+1 and multiples
        # of width, with the upper register bits both clear and set.
        for n in range(256):
            yield high | 1, n, n & 15
            yield mask // 3, (mask ^ 255) | n, (~n) & 15
    for i in range(256):
        yield rng.getrandbits(width), rng.getrandbits(width), i & 15


def generate(path):
    print(f"Unicorn {uc.__version__}, Keystone {ks.__version__}")
    rng = random.Random(219729)
    with path.open("w", encoding="ascii", newline="\n") as out:
        out.write("mode\top\ta\tb\tnzcv\tcond\tresult\tflags\twritten\n")
        for mode in ("A32", "W32", "X64"):
            width = 64 if mode == "X64" else 32
            engine = Reference(mode)
            rows = 0
            for op in instruction_list(mode) + ["PRED"]:
                for cond in conditions(op):
                    for a, b, seed in samples(op, width, rng):
                        value, flags = engine.sample(op, cond, a, b, seed)
                        written = writes(op, mode == "A32", b)
                        if (flags ^ seed) & ~written:
                            raise ValueError(f"Preserved flag changed for {mode} {op} {a:X} {b:X}")
                        out.write(f"{mode}\t{op}\t{a:X}\t{b:X}\t{seed:X}\t{cond:X}\t"
                                  f"{value:X}\t{flags:X}\t{written:X}\n")
                        rows += 1
            print(f"{mode} generated {rows:,} reference rows.", flush=True)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Usage: python reference.py destination.tsv")
    generate(Path(sys.argv[1]))

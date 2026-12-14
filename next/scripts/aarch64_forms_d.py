"""Batch d's forms, for `aarch64_forms.py`: conditional selects and compares, `tbz`,
bitfield moves and `extr`, multiplies and divides, shifts by a register, byte reversal and
counting, and logical operations with a number."""

from aarch64_operands import TEST_BIT, bitmask, condition, offset, unsigned, w, x

WIDTHS = [(64, x), (32, w)]


def register_width(width):
    """What a register of this many bits is, and the most a bit number in it can be."""
    return (x, 63) if width == 64 else (w, 31)


def batch_d():
    forms = []
    for width, register in WIDTHS:
        most = register_width(width)[1]
        three = [register("Rd", "zr"), register("Rn", "zr"), register("Rm", "zr")]
        for name in ("CSEL", "CSINC", "CSINV", "CSNEG"):
            forms.append((f"{name}_{width}_condsel", name.lower(), [*three, condition("cond")], "{0}, {1}, {2}, {3}"))
        for name in ("CCMP", "CCMN"):
            forms.append((f"{name}_{width}_condcmp_reg", name.lower(), [register("Rn", "zr"), register("Rm", "zr"), unsigned("nzcv"), condition("cond")], "{0}, {1}, #{2}, {3}"))
            forms.append((f"{name}_{width}_condcmp_imm", name.lower(), [register("Rn", "zr"), unsigned("imm5"), unsigned("nzcv"), condition("cond")], "{0}, #{1}, #{2}, {3}"))
        for name in ("UBFM", "SBFM", "BFM"):
            operands = [register("Rd", "zr"), register("Rn", "zr"), unsigned("immr", most=most), unsigned("imms", most=most)]
            forms.append((f"{name}_{width}M_bitfield", name.lower(), operands, "{0}, {1}, #{2}, #{3}"))
        forms.append((f"EXTR_{width}_extract", "extr", [*three, unsigned("imms", most=most)], "{0}, {1}, {2}, #{3}"))
        for name in ("MADD", "MSUB"):
            forms.append((f"{name}_{width}A_dp_3src", name.lower(), [*three, register("Ra", "zr")], "{0}, {1}, {2}, {3}"))
        for name in ("UDIV", "SDIV", "LSLV", "LSRV", "ASRV", "RORV"):
            forms.append((f"{name}_{width}_dp_2src", name.lower(), three, "{0}, {1}, {2}"))
        for name in ("RBIT", "REV16", "REV", "CLZ", "CLS"):
            forms.append((f"{name}_{width}_dp_1src", name.lower(), three[:2], "{0}, {1}"))
        for name in ("AND", "ORR", "EOR"):
            forms.append((f"{name}_{width}_log_imm", name.lower(), [register("Rd", "sp"), register("Rn", "zr"), bitmask(width == 64)], "{0}, {1}, #{2}"))
        forms.append((f"ANDS_{width}S_log_imm", "ands", [register("Rd", "zr"), register("Rn", "zr"), bitmask(width == 64)], "{0}, {1}, #{2}"))
    forms.append(("REV32_64_dp_1src", "rev32", [x("Rd", "zr"), x("Rn", "zr")], "{0}, {1}"))
    for name in ("SMADDL", "SMSUBL", "UMADDL", "UMSUBL"):
        forms.append((f"{name}_64WA_dp_3src", name.lower(), [x("Rd", "zr"), w("Rn", "zr"), w("Rm", "zr"), x("Ra", "zr")], "{0}, {1}, {2}, {3}"))
    for name in ("SMULH", "UMULH"):
        forms.append((f"{name}_64_dp_3src", name.lower(), [x("Rd", "zr"), x("Rn", "zr"), x("Rm", "zr")], "{0}, {1}, {2}"))
    for name in ("TBZ", "TBNZ"):
        forms.append((f"{name}_only_testbranch", name.lower(), [x("Rt", "zr"), TEST_BIT, offset("imm14")], "{0@1}, #{1}, #{2}"))
    return forms

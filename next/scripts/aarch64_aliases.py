"""The aliases `make-aarch64.py` writes: other names for some of a form's words, which people
read in its place, as `cmp` for `subs` into the zero register."""


def both_widths(names, mnemonic, fixed, syntax):
    """An alias of each of `names`, read where the operands `fixed` names have those values."""
    return [(name, mnemonic, fixed, syntax) for name in names]


ZR = 31
# The first condition that can't be inverted: al, then nv, which is al again.
AL = 14

# Cache and TLB maintenance, which are `sys` underneath: the alias's mnemonic and operation,
# its `op1`, `CRn`, `CRm` and `op2`, and whether it takes an address in a register.
MAINTENANCE = [
    ("dc", "ivac", 0, 7, 6, 1, True), ("dc", "isw", 0, 7, 6, 2, True), ("dc", "csw", 0, 7, 10, 2, True),
    ("dc", "cisw", 0, 7, 14, 2, True), ("dc", "zva", 3, 7, 4, 1, True), ("dc", "cvac", 3, 7, 10, 1, True),
    ("dc", "cvau", 3, 7, 11, 1, True), ("dc", "civac", 3, 7, 14, 1, True),
    ("ic", "ialluis", 0, 7, 1, 0, False), ("ic", "iallu", 0, 7, 5, 0, False), ("ic", "ivau", 3, 7, 5, 1, True),
    ("tlbi", "vmalle1is", 0, 8, 3, 0, False), ("tlbi", "vmalle1", 0, 8, 7, 0, False),
    ("tlbi", "vae1is", 0, 8, 3, 1, True), ("tlbi", "vae1", 0, 8, 7, 1, True),
    ("tlbi", "aside1is", 0, 8, 3, 2, True), ("tlbi", "aside1", 0, 8, 7, 2, True),
    ("tlbi", "vaae1is", 0, 8, 3, 3, True), ("tlbi", "vaae1", 0, 8, 7, 3, True),
    ("tlbi", "vale1is", 0, 8, 3, 5, True), ("tlbi", "vale1", 0, 8, 7, 5, True),
    ("tlbi", "alle2is", 4, 8, 3, 0, False), ("tlbi", "alle2", 4, 8, 7, 0, False),
    ("tlbi", "alle1is", 4, 8, 3, 4, False), ("tlbi", "alle1", 4, 8, 7, 4, False),
    ("tlbi", "vae2is", 4, 8, 3, 1, True), ("tlbi", "vae2", 4, 8, 7, 1, True),
]


def bitfield_aliases(width):
    """The bitfield moves' aliases, in the order Arm prefers them: its operands are Rd, Rn,
    immr and imms."""
    top, narrow_source = width - 1, "{1:w}" if width == 64 else "{1}"
    ubfm, sbfm, bfm = (f"{name}_{width}M_bitfield" for name in ("UBFM", "SBFM", "BFM"))
    extends = [(ubfm, "uxtb", {2: 0, 3: 7}, "{0}, {1}"), (ubfm, "uxth", {2: 0, 3: 15}, "{0}, {1}")] if width == 32 else []
    extends += [(sbfm, f"sxt{size}", {2: 0, 3: last}, "{0}, " + narrow_source) for size, last in (("b", 7), ("h", 15), ("w", 31)) if last < top]
    return [
        *extends,
        (ubfm, "lsr", {3: top}, "{0}, {1}, #{2}"),
        (ubfm, "lsl", {}, "{0}, {1}, #{-2/%d}" % width, [("Next", 3, 2)]),
        (ubfm, "ubfiz", {}, "{0}, {1}, #{-2/%d}, #{3+1}" % width, [("Before", 3, 2)]),
        (ubfm, "ubfx", {}, "{0}, {1}, #{2}, #{3-2}"),
        (sbfm, "asr", {3: top}, "{0}, {1}, #{2}"),
        (sbfm, "sbfiz", {}, "{0}, {1}, #{-2/%d}, #{3+1}" % width, [("Before", 3, 2)]),
        (sbfm, "sbfx", {}, "{0}, {1}, #{2}, #{3-2}"),
        (bfm, "bfi", {}, "{0}, {1}, #{-2/%d}, #{3+1}" % width, [("Before", 3, 2)]),
        (bfm, "bfxil", {}, "{0}, {1}, #{2}, #{3-2}"),
    ]


def batch_d_aliases():
    aliases = []
    for width in (64, 32):
        condsel = lambda name: f"{name}_{width}_condsel"  # noqa: E731
        aliases += [
            (condsel("CSINC"), "cset", {1: ZR, 2: ZR}, "{0}, {!3}", [("Below", 3, AL)]),
            (condsel("CSINC"), "cinc", {}, "{0}, {1}, {!3}", [("Same", 1, 2), ("Below", 3, AL)]),
            (condsel("CSINV"), "csetm", {1: ZR, 2: ZR}, "{0}, {!3}", [("Below", 3, AL)]),
            (condsel("CSINV"), "cinv", {}, "{0}, {1}, {!3}", [("Same", 1, 2), ("Below", 3, AL)]),
            (condsel("CSNEG"), "cneg", {}, "{0}, {1}, {!3}", [("Same", 1, 2), ("Below", 3, AL)]),
            (f"EXTR_{width}_extract", "ror", {}, "{0}, {1}, #{3}", [("Same", 1, 2)]),
            (f"MADD_{width}A_dp_3src", "mul", {3: ZR}, "{0}, {1}, {2}"),
            (f"MSUB_{width}A_dp_3src", "mneg", {3: ZR}, "{0}, {1}, {2}"),
            *[(f"{name}_{width}_dp_2src", name[:3].lower(), {}, "{0}, {1}, {2}") for name in ("LSLV", "LSRV", "ASRV", "RORV")],
            (f"ANDS_{width}S_log_imm", "tst", {0: ZR}, "{1}, #{2}"),
            *bitfield_aliases(width),
        ]
    for name, mnemonic in (("SMADDL", "smull"), ("SMSUBL", "smnegl"), ("UMADDL", "umull"), ("UMSUBL", "umnegl")):
        aliases.append((f"{name}_64WA_dp_3src", mnemonic, {3: ZR}, "{0}, {1}, {2}"))
    return aliases


def maintenance(mnemonic, operation, op1, crn, crm, op2, register):
    """An alias of `sys`, as `dc civac, x1`; one without a register has `xzr` in its place."""
    fixed = {0: op1, 1: crn, 2: crm, 3: op2}
    if not register:
        fixed[4] = ZR
    return ("SYS_CR_systeminstrs", mnemonic, fixed, operation + (", {4}" if register else ""))

# Aliases: the real form, the alias's mnemonic, the operands it fixes, by their place in the
# real form, and how it's written, naming the real form's operands. Reading tries them in
# this order, so where two could match a word, the first is what's read, as LLVM does.
ALIASES = [
    *both_widths(["SUBS_64_addsub_shift", "SUBS_32_addsub_shift"], "cmp", {0: ZR}, "{1}, {2}{3,4}"),
    *both_widths(["SUBS_64S_addsub_imm", "SUBS_32S_addsub_imm"], "cmp", {0: ZR}, "{1}, #{2}<, lsl #{3}>"),
    *both_widths(["ADDS_64_addsub_shift", "ADDS_32_addsub_shift"], "cmn", {0: ZR}, "{1}, {2}{3,4}"),
    *both_widths(["ADDS_64S_addsub_imm", "ADDS_32S_addsub_imm"], "cmn", {0: ZR}, "{1}, #{2}<, lsl #{3}>"),
    *both_widths(["ANDS_64_log_shift", "ANDS_32_log_shift"], "tst", {0: ZR}, "{1}, {2}{3,4}"),
    *both_widths(["ORR_64_log_shift", "ORR_32_log_shift"], "mov", {1: ZR, 3: 0, 4: 0}, "{0}, {2}"),
    *both_widths(["ORN_64_log_shift", "ORN_32_log_shift"], "mvn", {1: ZR}, "{0}, {2}{3,4}"),
    *both_widths(["SUB_64_addsub_shift", "SUB_32_addsub_shift"], "neg", {1: ZR}, "{0}, {2}{3,4}"),
    *both_widths(["SUBS_64_addsub_shift", "SUBS_32_addsub_shift"], "negs", {1: ZR}, "{0}, {2}{3,4}"),
    ("ISB_BI_barriers", "isb", {0: 15}, ""),
    *[maintenance(*each) for each in MAINTENANCE],
    *batch_d_aliases(),
]

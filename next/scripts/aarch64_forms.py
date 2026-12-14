"""The forms `make-aarch64.py` writes: Arm's name for each, its mnemonic, its operands, and how
it's written."""

from aarch64_operands import *  # noqa: F403, the kinds each form is made of
from aarch64_forms_d import batch_d


# Arm's name for each form, its mnemonic, its operands, and how it's written after the
# mnemonic, with a space unless it starts with a dot: `{n}` is operand n, `<text{n}>` is
# written only when operand n isn't 0, and `{t,a}` is a register's shift, type then
# amount, as `, lsr #4`, unless it's none at all.


def arithmetic_register(name, mnemonic, at_31):
    """`add` and the like on two registers, the second shifted, 64 and 32 bits wide: Arm's
    `addsub_shift`. `at_31` is what the result's register 31 is."""
    return [
        (f"{name}_64_addsub_shift", mnemonic, [x("Rd", at_31), x("Rn", "zr"), x("Rm", "zr"), shift_type("shift", rotate=False), unsigned("imm6")], "{0}, {1}, {2}{3,4}"),
        (f"{name}_32_addsub_shift", mnemonic, [w("Rd", at_31), w("Rn", "zr"), w("Rm", "zr"), shift_type("shift", rotate=False), unsigned("imm6", most=31)], "{0}, {1}, {2}{3,4}"),
    ]


# Loads and stores beyond `ldr` and `str` with an offset: Arm's name before its width, the
# mnemonic, the register's width, and the size of what's moved, as 2 to this power.
SINGLES = [
    ("LDR_64", "ldr", x, 3), ("LDR_32", "ldr", w, 2), ("STR_64", "str", x, 3), ("STR_32", "str", w, 2),
    ("LDRB_32", "ldrb", w, 0), ("STRB_32", "strb", w, 0), ("LDRH_32", "ldrh", w, 1), ("STRH_32", "strh", w, 1),
    ("LDRSB_64", "ldrsb", x, 0), ("LDRSB_32", "ldrsb", w, 0), ("LDRSH_64", "ldrsh", x, 1), ("LDRSH_32", "ldrsh", w, 1),
    ("LDRSW_64", "ldrsw", x, 2),
]
PAIRS = [("LDP_64", "ldp", x, 3), ("STP_64", "stp", x, 3), ("LDP_32", "ldp", w, 2), ("STP_32", "stp", w, 2), ("LDPSW_64", "ldpsw", x, 2)]


def memory_forms():
    """Each single load or store with an offset, unscaled, before (`[x1, #8]!`) and after
    (`[x1], #8`), and each pair in all three: writeback is forms, not a kind of operand, as
    `docs/vision.md` has it. `ldr` and `str` with an offset are already above."""
    forms = []
    for name, mnemonic, register, size in SINGLES:
        if not name.startswith(("LDR_", "STR_")):
            forms.append((f"{name}_ldst_pos", mnemonic, [register("Rt", "zr"), x("Rn", "sp"), unsigned("imm12", size)], "{0}, [{1}, #{2}]"))
        operands = [register("Rt", "zr"), x("Rn", "sp"), signed("imm9")]
        forms.append((f"{name}_ldst_immpre", mnemonic, operands, "{0}, [{1}, #{2}]!"))
        forms.append((f"{name}_ldst_immpost", mnemonic, operands, "{0}, [{1}], #{2}"))
        unscaled = name.replace("LDR", "LDUR", 1).replace("STR", "STUR", 1)
        forms.append((f"{unscaled}_ldst_unscaled", mnemonic.replace("ldr", "ldur", 1).replace("str", "stur", 1), operands, "{0}, [{1}, #{2}]"))
    for name, mnemonic, register, size in PAIRS:
        operands = [register("Rt", "zr"), register("Rt2", "zr"), x("Rn", "sp"), signed("imm7", size)]
        forms.append((f"{name}_ldstpair_off", mnemonic, operands, "{0}, {1}, [{2}, #{3}]"))
        forms.append((f"{name}_ldstpair_pre", mnemonic, operands, "{0}, {1}, [{2}, #{3}]!"))
        forms.append((f"{name}_ldstpair_post", mnemonic, operands, "{0}, {1}, [{2}], #{3}"))
    return forms


def logical_register(name, mnemonic):
    """`and` and the like on two registers, the second shifted: Arm's `log_shift`."""
    return [
        (f"{name}_64_log_shift", mnemonic, [x("Rd", "zr"), x("Rn", "zr"), x("Rm", "zr"), shift_type("shift"), unsigned("imm6")], "{0}, {1}, {2}{3,4}"),
        (f"{name}_32_log_shift", mnemonic, [w("Rd", "zr"), w("Rn", "zr"), w("Rm", "zr"), shift_type("shift"), unsigned("imm6", most=31)], "{0}, {1}, {2}{3,4}"),
    ]


FORMS = [
    ("ADD_64_addsub_imm", "add", [x("Rd", "sp"), x("Rn", "sp"), unsigned("imm12"), steps("sh", 12)], "{0}, {1}, #{2}<, lsl #{3}>"),
    ("ADD_32_addsub_imm", "add", [w("Rd", "sp"), w("Rn", "sp"), unsigned("imm12"), steps("sh", 12)], "{0}, {1}, #{2}<, lsl #{3}>"),
    ("ADDS_64S_addsub_imm", "adds", [x("Rd", "zr"), x("Rn", "sp"), unsigned("imm12"), steps("sh", 12)], "{0}, {1}, #{2}<, lsl #{3}>"),
    ("ADDS_32S_addsub_imm", "adds", [w("Rd", "zr"), w("Rn", "sp"), unsigned("imm12"), steps("sh", 12)], "{0}, {1}, #{2}<, lsl #{3}>"),
    ("SUB_64_addsub_imm", "sub", [x("Rd", "sp"), x("Rn", "sp"), unsigned("imm12"), steps("sh", 12)], "{0}, {1}, #{2}<, lsl #{3}>"),
    ("SUB_32_addsub_imm", "sub", [w("Rd", "sp"), w("Rn", "sp"), unsigned("imm12"), steps("sh", 12)], "{0}, {1}, #{2}<, lsl #{3}>"),
    ("SUBS_64S_addsub_imm", "subs", [x("Rd", "zr"), x("Rn", "sp"), unsigned("imm12"), steps("sh", 12)], "{0}, {1}, #{2}<, lsl #{3}>"),
    ("SUBS_32S_addsub_imm", "subs", [w("Rd", "zr"), w("Rn", "sp"), unsigned("imm12"), steps("sh", 12)], "{0}, {1}, #{2}<, lsl #{3}>"),
    ("MOVZ_64_movewide", "movz", [x("Rd", "zr"), unsigned("imm16"), steps("hw", 16)], "{0}, #{1}<, lsl #{2}>"),
    ("MOVZ_32_movewide", "movz", [w("Rd", "zr"), unsigned("imm16"), steps("hw", 16)], "{0}, #{1}<, lsl #{2}>"),
    ("MOVK_64_movewide", "movk", [x("Rd", "zr"), unsigned("imm16"), steps("hw", 16)], "{0}, #{1}<, lsl #{2}>"),
    ("MOVK_32_movewide", "movk", [w("Rd", "zr"), unsigned("imm16"), steps("hw", 16)], "{0}, #{1}<, lsl #{2}>"),
    *logical_register("ORR", "orr"),
    *arithmetic_register("ADD", "add", "zr"),
    *arithmetic_register("ADDS", "adds", "zr"),
    *arithmetic_register("SUB", "sub", "zr"),
    *arithmetic_register("SUBS", "subs", "zr"),
    *logical_register("AND", "and"),
    *logical_register("ANDS", "ands"),
    *logical_register("EOR", "eor"),
    *logical_register("EON", "eon"),
    *logical_register("BIC", "bic"),
    *logical_register("BICS", "bics"),
    *logical_register("ORN", "orn"),
    ("LDR_64_ldst_pos", "ldr", [x("Rt", "zr"), x("Rn", "sp"), unsigned("imm12", 3)], "{0}, [{1}, #{2}]"),
    ("LDR_32_ldst_pos", "ldr", [w("Rt", "zr"), x("Rn", "sp"), unsigned("imm12", 2)], "{0}, [{1}, #{2}]"),
    ("STR_64_ldst_pos", "str", [x("Rt", "zr"), x("Rn", "sp"), unsigned("imm12", 3)], "{0}, [{1}, #{2}]"),
    ("STR_32_ldst_pos", "str", [w("Rt", "zr"), x("Rn", "sp"), unsigned("imm12", 2)], "{0}, [{1}, #{2}]"),
    # The exclusive loads and stores an atomic change is made of.
    ("LDXR_LR64_ldstexclr", "ldxr", [x("Rt", "zr"), x("Rn", "sp")], "{0}, [{1}]"),
    ("LDXR_LR32_ldstexclr", "ldxr", [w("Rt", "zr"), x("Rn", "sp")], "{0}, [{1}]"),
    ("STXR_SR64_ldstexclr", "stxr", [w("Rs", "zr"), x("Rt", "zr"), x("Rn", "sp")], "{0}, {1}, [{2}]"),
    ("STXR_SR32_ldstexclr", "stxr", [w("Rs", "zr"), w("Rt", "zr"), x("Rn", "sp")], "{0}, {1}, [{2}]"),
    ("LDAXR_LR64_ldstexclr", "ldaxr", [x("Rt", "zr"), x("Rn", "sp")], "{0}, [{1}]"),
    ("LDAXR_LR32_ldstexclr", "ldaxr", [w("Rt", "zr"), x("Rn", "sp")], "{0}, [{1}]"),
    ("STLXR_SR64_ldstexclr", "stlxr", [w("Rs", "zr"), x("Rt", "zr"), x("Rn", "sp")], "{0}, {1}, [{2}]"),
    ("STLXR_SR32_ldstexclr", "stlxr", [w("Rs", "zr"), w("Rt", "zr"), x("Rn", "sp")], "{0}, {1}, [{2}]"),
    ("LDXRB_LR32_ldstexclr", "ldxrb", [w("Rt", "zr"), x("Rn", "sp")], "{0}, [{1}]"),
    ("STXRB_SR32_ldstexclr", "stxrb", [w("Rs", "zr"), w("Rt", "zr"), x("Rn", "sp")], "{0}, {1}, [{2}]"),
    ("B_only_branch_imm", "b", [offset("imm26")], "#{0}"),
    ("BL_only_branch_imm", "bl", [offset("imm26")], "#{0}"),
    ("B_only_condbranch", "b", [condition("cond"), offset("imm19")], ".{0} #{1}"),
    ("CBZ_64_compbranch", "cbz", [x("Rt", "zr"), offset("imm19")], "{0}, #{1}"),
    ("CBZ_32_compbranch", "cbz", [w("Rt", "zr"), offset("imm19")], "{0}, #{1}"),
    ("CBNZ_64_compbranch", "cbnz", [x("Rt", "zr"), offset("imm19")], "{0}, #{1}"),
    ("CBNZ_32_compbranch", "cbnz", [w("Rt", "zr"), offset("imm19")], "{0}, #{1}"),
    ("RET_64R_branch_reg", "ret", [x("Rn", "zr")], "{0}"),
    ("NOP_HI_hints", "nop", [], ""),
    ("SVC_EX_exception", "svc", [unsigned("imm16")], "#{0}"),
    ("MRS_RS_systemmove", "mrs", [x("Rt", "zr"), SYSTEM_REGISTER], "{0}, {1}"),
    ("MSR_SR_systemmove", "msr", [SYSTEM_REGISTER, x("Rt", "zr")], "{0}, {1}"),
    ("MSR_SI_pstate", "msr", [PSTATE, unsigned("CRm")], "{0}, #{1}"),
    ("DSB_BO_barriers", "dsb", [barrier("CRm")], "{0}"),
    ("DMB_BO_barriers", "dmb", [barrier("CRm")], "{0}"),
    ("ISB_BI_barriers", "isb", [barrier("CRm", named=False)], "{0}"),
    ("SYS_CR_systeminstrs", "sys", [unsigned("op1"), unsigned("CRn"), unsigned("CRm"), unsigned("op2"), x("Rt", "zr")], "#{0}, c{1}, c{2}, #{3}, {4}"),
    ("WFE_HI_hints", "wfe", [], ""),
    ("WFI_HI_hints", "wfi", [], ""),
    ("SEV_HI_hints", "sev", [], ""),
    ("SEVL_HI_hints", "sevl", [], ""),
    ("YIELD_HI_hints", "yield", [], ""),
    ("ERET_64E_branch_reg", "eret", [], ""),
    ("BRK_EX_exception", "brk", [unsigned("imm16")], "#{0}"),
    ("HVC_EX_exception", "hvc", [unsigned("imm16")], "#{0}"),
    ("SMC_EX_exception", "smc", [unsigned("imm16")], "#{0}"),
    *memory_forms(),
    ("ADR_only_pcreladdr", "adr", [x("Rd", "zr"), address(False)], "{0}, #{1}"),
    ("ADRP_only_pcreladdr", "adrp", [x("Rd", "zr"), address(True)], "{0}, #{1}"),
    *batch_d(),
]

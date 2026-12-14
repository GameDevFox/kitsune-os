"""The kinds of operand `make-aarch64.py` writes, as `aarch64::Operand` has them."""


def x(field, at_31):
    """A 64-bit register, where 31 means the stack pointer ("sp") or the zero register ("zr")."""
    return ("Register", {"field": field, "wide": True, "at_31": at_31})


def w(field, at_31):
    return ("Register", {"field": field, "wide": False, "at_31": at_31})


def unsigned(field, scale=0, most=None):
    """A number stored divided by 2^scale, such as a load's offset in whole words, up to
    `most` stored, or all the field holds."""
    return ("Unsigned", {"field": field, "scale": scale, "most": most})


def offset(field):
    """A branch's distance in bytes, signed, stored in whole instructions."""
    return ("Offset", {"field": field})


def signed(field, scale=0):
    """A number that can be below 0, stored divided by 2^scale, such as a pair's offset in
    whole registers."""
    return ("Signed", {"field": field, "scale": scale})


def steps(field, step):
    """A choice of multiples of `step`, such as a shift of 0 or 12."""
    return ("Steps", {"field": field, "step": step})


def shift_type(field, rotate=True):
    """lsl, lsr, asr, and ror where `rotate`: arithmetic has no rotate, and reserves it."""
    return ("ShiftType", {"field": field, "rotate": rotate})


def condition(field):
    return ("Condition", {"field": field})


SYSTEM_REGISTER = ("SystemRegister", {"fields": ["o0", "op1", "CRn", "CRm", "op2"]})
# A PSTATE field, by `op1` and `op2`, which only the names in `aarch64::PSTATE_FIELDS` are.
PSTATE = ("Pstate", {"fields": ["op1", "op2"]})


def barrier(field, named=True):
    """A barrier's option, by name where `named`, as `dsb` has, or `isb`, which names only sy."""
    return ("Barrier", {"field": field, "named": named})


def address(page):
    """How far an address is from the instruction, in bytes, or 4 KB pages where `page`, its
    low two bits in immlo and the rest in immhi."""
    return ("Address", {"fields": ["immlo", "immhi"], "page": page})


def bitmask(wide):
    """A logical operation's number, a repeated pattern of ones, in a register 64 bits wide
    or 32: `aarch64::Operand::Bitmask`. A 32-bit form fixes N at 0."""
    return ("Bitmask", {"fields": ["N", "immr", "imms"], "wide": wide})


# The bit `tbz` tests, 0 to 63: its top bit in b5, the rest in b40.
TEST_BIT = ("TestBit", {"fields": ["b40", "b5"]})

# Multi-field operands: the fields each lives in.
MULTI_FIELD = ("SystemRegister", "Pstate", "Address", "Bitmask", "TestBit")

#!/usr/bin/env python3
"""Writes aarch64/src/forms.rs, the instruction forms the `aarch64` crate encodes and decodes.

Usage: make-aarch64.py INSTRUCTIONS_JSON

INSTRUCTIONS_JSON is `Instructions.json` from Arm's open-source Machine Readable
Specification, AARCHMRS, under the BSD 3-Clause licence that `aarch64/NOTICE` repeats. A
copy of its package can be had with:

    git clone --depth 1 https://kernel.googlesource.com/pub/scm/linux/kernel/git/maz/AARCHMRS target/aarchmrs

Each form's bits come from Arm's data: the fixed bits of the instruction and of every
group above it, and where each field lies. What each operand means, and how it's written,
is ours, in `aarch64_forms.py` and `aarch64_aliases.py` beside this, as the open-source
package leaves out descriptions; this checks every field it names against Arm's, so a slip
can't pass unnoticed.
"""
import json
import sys
from pathlib import Path

# Its own folder's modules, without leaving compiled copies there.
sys.dont_write_bytecode = True
from aarch64_aliases import ALIASES  # noqa: E402
from aarch64_arm import layout  # noqa: E402
from aarch64_forms import FORMS  # noqa: E402
from aarch64_operands import MULTI_FIELD  # noqa: E402

NEXT = Path(__file__).resolve().parent.parent
OUTPUT = NEXT / "aarch64/src/forms.rs"
WORD_BITS = 32


def find(node, name, above=()):
    """The instruction called `name`, and every node above it, outermost first."""
    if isinstance(node, dict):
        if node.get("_type") == "Instruction.Instruction" and node.get("name") == name:
            return [*above, node]
        children = [value for value in node.values() if isinstance(value, (list, dict))]
        for child in children:
            found = find(child, name, (*above, node) if "encoding" in node else above)
            if found:
                return found
    elif isinstance(node, list):
        for child in node:
            found = find(child, name, above)
            if found:
                return found
    return None


def free_field(form, fields, name, mask):
    """The free bits of a field an operand lives in, checked to be Arm's: all of them, or
    its low bits when Arm fixes its high ones, as 32-bit `movz` fixes `hw`'s top bit."""
    if name not in fields:
        raise SystemExit(f"{form}: Arm's form has no field {name}, only {sorted(fields)}")
    start, width, text = fields[name]
    fixed_high = len(text) - len(text.lstrip("01"))
    free_width = width - fixed_high
    if set(text[fixed_high:]) != {"x"} or mask >> start & ((1 << free_width) - 1):
        raise SystemExit(f"{form}: {name} is {text}: not free, or its free bits aren't all at its bottom")
    return start, free_width


def rust_field(start, width):
    return f"Field {{ start: {start}, width: {width} }}"


def rust_operand(form, kind, details, fields, mask):
    if kind == "Bitmask":
        # A 32-bit form fixes N, which it still names, at 0, so N needn't be free.
        start, width, _ = fields["N"]
        n = rust_field(start, width) if not details["wide"] else rust_field(*free_field(form, fields, "N", mask))
        immr, imms = (rust_field(*free_field(form, fields, name, mask)) for name in ("immr", "imms"))
        return f"Operand::Bitmask {{ n: {n}, immr: {immr}, imms: {imms}, wide: {str(details['wide']).lower()} }}"
    if kind == "TestBit":
        low, high = (rust_field(*free_field(form, fields, name, mask)) for name in details["fields"])
        return f"Operand::TestBit {{ low: {low}, high: {high} }}"
    if kind == "Address":
        low, high = (rust_field(*free_field(form, fields, name, mask)) for name in details["fields"])
        return f"Operand::Address {{ low: {low}, high: {high}, page: {str(details['page']).lower()} }}"
    if kind in MULTI_FIELD:
        parts = ", ".join(rust_field(*free_field(form, fields, name, mask)) for name in details["fields"])
        return f"Operand::{kind}([{parts}])"
    field = rust_field(*free_field(form, fields, details["field"], mask))
    if kind == "Register":
        special = "Special::Stack" if details["at_31"] == "sp" else "Special::Zero"
        return f"Operand::Register {{ field: {field}, wide: {str(details['wide']).lower()}, at_31: {special} }}"
    if kind == "Barrier":
        return f"Operand::Barrier {{ field: {field}, named: {str(details['named']).lower()} }}"
    if kind == "ShiftType":
        return f"Operand::ShiftType {{ field: {field}, rotate: {str(details['rotate']).lower()} }}"
    if kind == "Unsigned":
        start, width = free_field(form, fields, details["field"], mask)
        most = (1 << width) - 1 if details["most"] is None else details["most"]
        return f"Operand::Unsigned {{ field: {field}, scale: {details['scale']}, most: {most} }}"
    if kind == "Signed":
        return f"Operand::Signed {{ field: {field}, scale: {details['scale']} }}"
    if kind == "Steps":
        return f"Operand::Steps {{ field: {field}, step: {details['step']} }}"
    return f"Operand::{kind} {{ field: {field} }}"


def rust_piece(inside):
    """What's between braces in a syntax, as one of `aarch64::Piece`'s: `n`, an operand;
    `t,a`, a shift; `n:w`, a register written 32 bits wide; `r@b`, `tbz`'s register by its
    bit's half; and what an alias works out: `!n`, a condition inverted; `-n/W`, `W - n`;
    `n+1`; and `a-b`, `a - b + 1`."""
    if "," in inside:
        kind, amount = inside.split(",")
        return f"Piece::Shift({kind}, {amount})"
    if inside.endswith(":w"):
        return f"Piece::Narrow({inside[:-2]})"
    if "@" in inside:
        register, bit = inside.split("@")
        return f"Piece::Tested({register}, {bit})"
    if inside.startswith("!"):
        return f"Piece::Derived(Derived::Inverted({inside[1:]}))"
    if inside.startswith("-"):
        index, width = inside[1:].split("/")
        return f"Piece::Derived(Derived::Opposite({index}, {width}))"
    if inside.endswith("+1"):
        return f"Piece::Derived(Derived::Next({inside[:-2]}))"
    if "-" in inside:
        last, first = inside.split("-")
        return f"Piece::Derived(Derived::Span({last}, {first}))"
    return f"Piece::Operand({int(inside)})"


def rust_syntax(syntax):
    """A syntax, as the pieces `aarch64::Piece` has: `<text{n}>` is written only when operand
    n isn't 0, and `rust_piece` says what's between braces."""
    pieces, at = [], 0
    while at < len(syntax):
        if syntax[at] == "{":
            end = syntax.index("}", at)
            pieces.append(rust_piece(syntax[at + 1:end]))
        elif syntax[at] == "<":
            end = syntax.index(">", at)
            text, _, operand = syntax[at + 1:end].partition("{")
            pieces.append(f"Piece::IfNotZero({json.dumps(text)}, {operand.rstrip('}')})")
        else:
            end = min([index for index in (syntax.find("{", at), syntax.find("<", at)) if index != -1] or [len(syntax)]) - 1
            pieces.append(f"Piece::Text({json.dumps(syntax[at:end + 1])})")
        at = end + 1
    return ", ".join(pieces)


def main():
    instructions = json.loads(Path(sys.argv[1]).read_text())
    meta = instructions["_meta"]["version"]
    a64 = next(group for group in instructions["instructions"] if group["name"] == "A64")
    lines = [
        "//! The instruction forms the crate knows, written by `scripts/make-aarch64.py`, so don't",
        "//! edit it by hand. Each form's bits come from Arm's Machine Readable Specification,",
        f"//! release {meta['ref']}, schema {meta['schema']}, under the BSD 3-Clause licence in `NOTICE`;",
        "//! what its operands mean, and how it's written, are the script's.",
        "",
        "use crate::{Alias, Derived, Field, Form, Operand, Piece, Rule, Special};",
        "",
        "// A static, not a const: a const is copied into each crate that uses it, three in the",
        "// kernel, 31 KB more than one.",
        "pub static FORMS: &[Form] = &[",
    ]
    for name, mnemonic, operands, syntax in FORMS:
        path = find(a64, name)
        if path is None:
            raise SystemExit(f"{name}: not in Arm's A64 forms")
        mask, bits, fields = layout(path)
        rust_operands = ", ".join(rust_operand(name, kind, details, fields, mask) for kind, details in operands)
        covered = mask
        for kind, details in operands:
            names = details["fields"] if kind in MULTI_FIELD else [details["field"]]
            for field in names:
                start, width, _ = fields[field]
                covered |= ((1 << width) - 1) << start
        if covered != (1 << WORD_BITS) - 1:
            raise SystemExit(f"{name}: bits {(~covered) & 0xFFFFFFFF:#010x} are neither fixed nor an operand's")
        lines += [
            "    Form {",
            f"        name: {json.dumps(name)},",
            f"        mnemonic: {json.dumps(mnemonic)},",
            f"        mask: {mask:#010x},",
            f"        bits: {bits:#010x},",
            f"        operands: &[{rust_operands}],",
            f"        syntax: &[{rust_syntax(syntax if not syntax or syntax.startswith('.') else ' ' + syntax)}],",
            "    },",
        ]
    lines += ["];", "", "pub static ALIASES: &[Alias] = &["]
    operand_counts = {name: len(operands) for name, _, operands, _ in FORMS}
    for name, mnemonic, fixed, syntax, *more in ALIASES:
        rules = more[0] if more else []
        if name not in operand_counts:
            raise SystemExit(f"{mnemonic}: an alias of {name}, which isn't in FORMS")
        if any(index >= operand_counts[name] for index in fixed):
            raise SystemExit(f"{mnemonic}: fixes an operand {name} doesn't have")
        rust_fixed = ", ".join(f"({index}, {value})" for index, value in fixed.items())
        rust_rules = ", ".join(f"Rule::{rule}({', '.join(map(str, numbers))})" for rule, *numbers in rules)
        lines += [
            "    Alias {",
            f"        form: {json.dumps(name)},",
            f"        mnemonic: {json.dumps(mnemonic)},",
            f"        fixed: &[{rust_fixed}],",
            f"        rules: &[{rust_rules}],",
            f"        syntax: &[{rust_syntax(' ' + syntax if syntax else '')}],",
            "    },",
        ]
    lines += ["];", ""]
    OUTPUT.write_text("\n".join(lines))
    registers = write_system_registers(Path(sys.argv[1]).with_name("Registers.json"), meta)
    print(f"make-aarch64: {len(FORMS)} forms, {len(ALIASES)} aliases and {registers} system registers from release {meta['ref']}")


def write_system_registers(path, meta):
    """Writes `system_registers.rs`: each AArch64 system register `mrs` and `msr` name, by
    its encoding. Left out: those whose encoding has a part numbered by an index, such as
    `DBGBVR<m>_EL1`, and any encoding with different names for reading and writing."""
    names = {}
    for register in json.loads(path.read_text()):
        if register.get("state") != "AArch64":
            continue
        for accessor in register.get("accessors") or []:
            if accessor.get("name") not in ("A64.MRS", "A64.MSRregister"):
                continue
            for encoding in accessor.get("encoding") or []:
                name, parts = encoding["asmvalue"], encoding["encodings"]
                bits = [parts.get(part, {}).get("value", "").strip("'") for part in ("op0", "op1", "CRn", "CRm", "op2")]
                if "<" in name or any(not bit or set(bit) - set("01") for bit in bits):
                    continue
                value = 0
                for bit, width in zip(bits, (2, 3, 4, 4, 3)):
                    value = value << width | int(bit, 2)
                names.setdefault(value, set()).add(name)
    single = sorted((value, next(iter(each))) for value, each in names.items() if len(each) == 1)
    lines = [
        "//! AArch64 system registers by name, written by `scripts/make-aarch64.py`, so don't edit",
        "//! it by hand: from Arm's Machine Readable Specification, release",
        f"//! {meta['ref']}, under the BSD 3-Clause licence in `NOTICE`. Each is",
        "//! `op0:op1:CRn:CRm:op2`, packed as `aarch64::Operand::SystemRegister` holds it, in order.",
        "",
        "pub static SYSTEM_REGISTERS: &[(u16, &str)] = &[",
        *[f"    ({value:#06x}, {json.dumps(name)})," for value, name in single],
        "];",
        "",
    ]
    (OUTPUT.parent / "system_registers.rs").write_text("\n".join(lines))
    return len(single)


main()

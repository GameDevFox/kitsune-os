#!/usr/bin/env python3
"""Makes `aarch64/src/recognized_table.rs`, the encodings Kitsune recognizes without reading.

Usage: make-recognized.py INSTRUCTIONS_JSON

INSTRUCTIONS_JSON is `Instructions.json` from Arm's Machine Readable Specification, as for
`make-aarch64.py`. This takes every A64 encoding the Pi 4's processor has, with no hand
work: its fixed bits, its name and mnemonic, and its fields under Arm's names. Arm's
conditions on an encoding are features, which this settles for that processor, and tests of
its fields, which become patterns a word must match or must not, so that the encodings
never overlap except where one is more specific than another, as `nop` is than `hint`.
"""
import json
import sys
from pathlib import Path

sys.dont_write_bytecode = True
from aarch64_arm import layout, pattern  # noqa: E402

NEXT = Path(__file__).resolve().parent.parent
OUTPUT = NEXT / "aarch64/src/recognized_table.rs"
# The Pi 4's BCM2711 is a Cortex-A72, an Armv8.0-A processor built without the optional
# cryptography instructions: Linux lists its features as fp, asimd and crc32.
FEATURES = {"FEAT_FP", "FEAT_AdvSIMD", "FEAT_CRC32"}
WORD_MASK = 0xFFFF_FFFF
# The table's indexes are u16 and its counts u8.
MOST_INDEXED = 0xFFFF
MOST_COUNTED = 0xFF


class Unreadable(Exception):
    """A condition this doesn't know how to read."""


def field_pattern(fields, name, text):
    """A field's pattern as a mask and value over the whole word."""
    start, width, _ = fields[name]
    if len(text) != width:
        raise Unreadable(f"{name} is {width} bits, but is tested against {text!r}")
    mask = value = 0
    for index, bit in enumerate(text):
        position = start + width - 1 - index
        if bit != "x":
            mask |= 1 << position
            value |= int(bit) << position
    return mask, value


def both(first, second):
    """Patterns a word matches if it matches one of `first` and one of `second`."""
    combined = []
    for mask_a, value_a in first:
        for mask_b, value_b in second:
            if (value_a ^ value_b) & mask_a & mask_b == 0:
                combined.append((mask_a | mask_b, value_a | value_b))
    return combined


def matching(node, fields):
    """The patterns of one of which a field test is true, or None if it isn't one."""
    kind = node["_type"]
    if kind != "AST.BinaryOp":
        return None
    op, left, right = node["op"], node["left"], node["right"]
    if op == "==" and left["_type"] == "AST.Identifier" and right["_type"] == "Values.Value":
        return [field_pattern(fields, left["value"], pattern(right))]
    if op == "IN" and left["_type"] == "AST.Identifier" and right["_type"] == "AST.Set":
        return [field_pattern(fields, left["value"], pattern(value)) for value in right["values"]]
    if op in ("&&", "||"):
        first, second = matching(left, fields), matching(right, fields)
        if first is None or second is None:
            return None
        return both(first, second) if op == "&&" else first + second
    return None


def condition(node, fields):
    """True, False, or the patterns a word must match, one of each list, and must not."""
    kind = node["_type"]
    if kind == "AST.Bool":
        return node["value"]
    if kind == "AST.Function" and node["name"] == "IsFeatureImplemented":
        return node["arguments"][0]["value"] in FEATURES
    if kind == "AST.UnaryOp" and node["op"] == "!":
        found = matching(node["expr"], fields)
        if found is not None:
            return [], found
        inner = condition(node["expr"], fields)
        if isinstance(inner, bool):
            return not inner
        required, excluded = inner
        if excluded or len(required) != 1:
            raise Unreadable("the opposite of more than one test")
        return [], required[0]
    if kind == "AST.BinaryOp" and node["op"] == "!=":
        return [], matching({**node, "op": "=="}, fields)
    if kind == "AST.BinaryOp" and node["op"] in ("&&", "||"):
        # A missing feature settles it before a test this can't read.
        sides = []
        for side in (node["left"], node["right"]):
            try:
                sides.append(condition(side, fields))
            except Unreadable:
                sides.append(None)
        if node["op"] == "&&" and False in sides or node["op"] == "||" and True in sides:
            return node["op"] == "||"
        if None in sides:
            raise Unreadable(json.dumps(node)[:200])
        first, second = sides
        if isinstance(first, bool):
            return second
        if isinstance(second, bool):
            return first
        if node["op"] == "&&":
            return first[0] + second[0], first[1] + second[1]
        if first[1] or second[1] or len(first[0]) != 1 or len(second[0]) != 1:
            raise Unreadable("either of two tests that aren't plain matches")
        return [first[0][0] + second[0][0]], []
    found = matching(node, fields)
    if found is None:
        raise Unreadable(json.dumps(node)[:200])
    return [found], []


def mnemonic(instruction):
    """The assembly up to its first operand, lowercase, as Arm writes it: an optional 2 as
    `addhn{2}`, and a choice after a dot as `b.<cond>`."""
    text = ""
    for symbol in instruction["assembly"]["symbols"]:
        if symbol["_type"] == "Instruction.Symbols.Literal":
            text += symbol["value"].lower()
            continue
        rule = symbol["rule_id"].split("__")[0].removesuffix("_option")
        if rule == "s_2":
            text += "{2}"
        elif text.endswith("."):
            text += "<" + rule + ">"
        else:
            # A space, or an optional operand that brings its own, as `ret`'s register.
            break
    return text


def instructions(node, above=()):
    """Every A64 instruction, with the nodes above it that carry encodings, outermost first."""
    if node.get("_type") == "Instruction.Instruction":
        yield (*above, node)
        return
    for child in node.get("children") or []:
        yield from instructions(child, (*above, node))


def encodings(data):
    """Each encoding the processor has: its name, mnemonic, mask, fixed bits, the patterns
    it must not match, and its fields, as (name, start, width) from the highest."""
    a64 = next(each for each in data["instructions"] if each["name"] == "A64")
    found = []
    for path in instructions(a64):
        mask, bits, fields = layout(path)
        required, excluded, unreadable = [], [], None
        for node in path:
            if node.get("condition") is None:
                continue
            try:
                settled = condition(node["condition"], fields)
            except Unreadable as error:
                unreadable = error
                continue
            if settled is False:
                break
            if settled is not True:
                required += settled[0]
                excluded += settled[1]
        else:
            if unreadable:
                raise SystemExit(f"{path[-1]['name']}: {unreadable}")
            name = path[-1]["name"]
            # Arm writes what a word must match into the fixed bits, as `ld1`'s immediate
            # form's `Rm` of 11111, so no encoding the Pi has tests for it in a condition.
            if required:
                raise SystemExit(f"{name}: a condition a word must match, which this doesn't handle")
            # A pattern its fixed bits already rule out never matches, so needn't be kept.
            excluded = sorted({each for each in excluded if (each[1] ^ bits) & each[0] & mask == 0})
            # Its own fields: the groups above it name theirs too, which overlap them.
            _, _, own = layout(path[-1:])
            free = [(field, start, width) for field, (start, width, _) in own.items() if ~mask >> start & ((1 << width) - 1)]
            free.sort(key=lambda field: -field[1])
            for (higher, start, _), (lower, lower_start, lower_width) in zip(free, free[1:]):
                if lower_start + lower_width > start:
                    raise SystemExit(f"{name}: its fields {higher} and {lower} overlap")
            found.append((name, mnemonic(path[-1]), mask, bits, excluded, free))
    # The most specific first, so the first that matches is the one meant.
    found.sort(key=lambda encoding: -bin(encoding[2]).count("1"))
    return found


def check_disjoint(found):
    """That a word two encodings both match is always taken by the more specific one: its
    fixed bits are the other's and more, as `nop`'s are `hint`'s. Words they share that one
    of them excludes, as a register form of a load excludes its immediate form's, don't
    count."""
    for index, (name_a, _, mask_a, bits_a, excluded_a, _) in enumerate(found):
        for name_b, _, mask_b, bits_b, excluded_b, _ in found[index + 1:]:
            if (bits_a ^ bits_b) & mask_a & mask_b:
                continue
            shared_mask, shared_bits = mask_a | mask_b, bits_a | bits_b
            if any(mask & shared_mask == mask and (value ^ shared_bits) & mask == 0 for mask, value in excluded_a + excluded_b):
                continue
            if mask_a & mask_b != mask_b or mask_a == mask_b:
                raise SystemExit(f"{name_a} and {name_b} overlap, and neither is more specific")


def index_of(table, item):
    if item not in table:
        table.append(item)
    return table.index(item)


def rust(found, release):
    names = ""
    mnemonics, field_names, fields, excluded = [], [], [], []
    rows = []
    for name, text, mask, bits, exclusions, free in found:
        name_at = len(names)
        names += name
        fields_at = len(fields)
        fields += [(index_of(field_names, field), start, width) for field, start, width in free]
        excluded_at = len(excluded)
        excluded += exclusions
        if max(name_at, fields_at, excluded_at, len(mnemonics)) > MOST_INDEXED or max(len(name), len(free), len(exclusions)) > MOST_COUNTED:
            raise SystemExit(f"{name}: past what the table's indexes can hold")
        rows.append(
            f"    Encoding {{ mask: {mask:#010x}, bits: {bits:#010x}, name: ({name_at}, {len(name)}), mnemonic: {index_of(mnemonics, text)}, "
            f"fields: ({fields_at}, {len(free)}), excluded: ({excluded_at}, {len(exclusions)}) }},"
        )
    quoted = lambda items: "".join(f"    {json.dumps(item)},\n" for item in items)
    return (
        "//! Generated by `scripts/make-recognized.py` from Arm's Machine Readable Specification,\n"
        f"//! release {release}, under the BSD 3-Clause licence in `aarch64/NOTICE`. Don't edit it by hand.\n\n"
        "use crate::recognized::Encoding;\n\n"
        f"pub static ENCODINGS: [Encoding; {len(rows)}] = [\n" + "\n".join(rows) + "\n];\n\n"
        f"pub static NAMES: &str = {json.dumps(names)};\n\n"
        f"pub static MNEMONICS: [&str; {len(mnemonics)}] = [\n{quoted(mnemonics)}];\n\n"
        f"pub static FIELD_NAMES: [&str; {len(field_names)}] = [\n{quoted(field_names)}];\n\n"
        "/// Each field: its name's index, its lowest bit and its width.\n"
        f"pub static FIELDS: [(u8, u8, u8); {len(fields)}] = [\n" + "".join(f"    ({n}, {s}, {w}),\n" for n, s, w in fields) + "];\n\n"
        "/// Patterns, as a mask and value, that some encoding's words mustn't match.\n"
        f"pub static EXCLUDED: [(u32, u32); {len(excluded)}] = [\n" + "".join(f"    ({m:#010x}, {v:#010x}),\n" for m, v in excluded) + "];\n"
    )


def main():
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    data = json.loads(Path(sys.argv[1]).read_text())
    found = encodings(data)
    check_disjoint(found)
    release = data["_meta"]["version"]["ref"]
    OUTPUT.write_text(rust(found, release))
    print(f"make-recognized: {len(found)} encodings from release {release}")


main()

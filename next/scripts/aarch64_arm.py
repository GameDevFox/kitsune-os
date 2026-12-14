"""Reading Arm's Machine Readable Specification, for `make-aarch64.py` and
`make-recognized.py`."""


def pattern(value):
    """A value's bits, as Arm writes them in quotes, each 0, 1 or x for either."""
    text = value["value"].strip("'")
    if any(bit not in "01x" for bit in text):
        raise SystemExit(f"a bit pattern this doesn't understand: {text!r}")
    return text


def layout(path):
    """The fixed bits' mask and value, and each named field's start, width and pattern."""
    mask = bits = 0
    fields = {}
    for node in path:
        encoding = node.get("encoding") or {}
        for item in encoding.get("values", []):
            start, width = item["range"]["start"], item["range"]["width"]
            text = pattern(item["value"])
            if len(text) != width:
                raise SystemExit(f"{item}: a {width}-bit range with {len(text)} bits")
            for index, bit in enumerate(text):
                position = start + width - 1 - index
                if bit != "x":
                    mask |= 1 << position
                    bits = bits & ~(1 << position) | int(bit) << position
            if item["_type"] == "Instruction.Encodeset.Field":
                fields[item["name"]] = (start, width, text)
    return mask, bits, fields

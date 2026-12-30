"""Writes a .DS_Store: a buddy allocated file that holds a B-tree, here with a single leaf. Big endian.

    0     the header, after four bytes that no offset counts
    64    the superblock of the B-tree
    2048  the list of blocks and of what is free
    4096  the leaf with all records
"""
import plistlib
import struct

PAGE = 4096
TREE, LEAF, BLOCKS = (64, 5), (4096, 12), (2048, 11)  # offset, and the size as a power of two


def blob(data):
    return b"blob", struct.pack(">I", len(data)) + data


def plist(values):
    return blob(plistlib.dumps(values, fmt=plistlib.FMT_BINARY))


def long(value):
    return b"long", struct.pack(">I", value)


def kind(code):
    return b"type", code


def place(x, y):
    """The middle of an icon, from the upper left corner of the window's content."""
    return blob(struct.pack(">IIIHH", x, y, 0xFFFFFFFF, 0xFFFF, 0))


def leaf(records):
    """`records` maps (file name, code) to a value from the functions above."""
    body = b""
    # Finder looks them up by name, whatever the case, and then by code.
    for (name, code), (type_, data) in sorted(records.items(), key=lambda item: (item[0][0].lower(), item[0][1])):
        wide = name.encode("utf-16-be")
        body += struct.pack(">I", len(wide) // 2) + wide + code + type_ + data
    page = struct.pack(">II", 0, len(records)) + body
    assert len(page) <= PAGE, "one leaf is not enough"
    return page.ljust(PAGE, b"\0")


def free_lists(used):
    """Halves the 2 GB of the address space until what is left over is either used or free."""
    free = [[] for _ in range(32)]

    def split(offset, width):
        inside = [(o, w) for o, w in used if offset <= o < offset + (1 << width)]
        if not inside:
            free[width].append(offset)
        elif inside != [(offset, width)]:
            split(offset, width - 1)
            split(offset + (1 << width - 1), width - 1)

    split(0, 31)
    return free


def dump(records):
    blocks = [BLOCKS, TREE, LEAF]
    # The number of the leaf, levels above it, records, nodes, size of a page.
    tree = struct.pack(">5I", 2, 0, len(records), 1, PAGE)
    table = struct.pack(">II", len(blocks), 0)
    table += struct.pack(">256I", *(offset | width for offset, width in blocks), *[0] * (256 - len(blocks)))
    table += struct.pack(">IB4sI", 1, 4, b"DSDB", 1)
    for offsets in free_lists([(0, 5), *blocks]):
        table += struct.pack(f">I{len(offsets)}I", len(offsets), *offsets)
    size = 1 << BLOCKS[1]
    assert len(table) <= size

    file = bytearray(4 + LEAF[0] + PAGE)
    header = struct.pack(">I4sIII", 1, b"Bud1", BLOCKS[0], size, BLOCKS[0])
    header += bytes.fromhex("0000100c 00000087 0000200b 00000000")
    for at, data in ((0, header), (4 + TREE[0], tree), (4 + BLOCKS[0], table), (4 + LEAF[0], leaf(records))):
        file[at : at + len(data)] = data
    return bytes(file)

"""The two ways in which Finder remembers the background picture: an alias record and a bookmark.

Both are written by hand. The ones that macOS makes also name the disk and the folders of the Mac that built the image.
"""
import os
import struct
import time
from ctypes import CDLL, create_string_buffer, get_errno
from pathlib import Path

MAC_EPOCH, COCOA_EPOCH = -2082844800, 978307200


class Target:
    """A file on a mounted image, as it will be found once the image is mounted in /Volumes."""

    def __init__(self, mount, file, volume):
        self.volume = volume
        self.parts = Path(file).relative_to(mount).parts
        self.ids = [os.stat(Path(mount, *self.parts[:n])).st_ino for n in range(len(self.parts) + 1)]
        self.born = os.stat(file).st_birthtime
        self.volume_born = os.stat(mount).st_birthtime
        info = os.statvfs(mount)
        self.volume_size = info.f_blocks * info.f_frsize
        self.uuid = volume_uuid(mount)

    @property
    def root(self):
        return f"/Volumes/{self.volume}"


def volume_uuid(mount):
    """getattrlist(2) with ATTR_VOL_INFO | ATTR_VOL_UUID."""
    wanted = struct.pack("=HHIIIII", 5, 0, 0, 0x80000000 | 0x00040000, 0, 0, 0)
    found = create_string_buffer(20)
    if CDLL(None, use_errno=True).getattrlist(os.fsencode(mount), wanted, found, 20, 0):
        raise OSError(get_errno(), "getattrlist", str(mount))
    h = found.raw[4:].hex().upper()
    return "-".join((h[:8], h[8:12], h[12:16], h[16:20], h[20:]))


def pascal(text, room):
    data = text.encode("mac_roman")
    assert len(data) < room, text
    return bytes([len(data)]) + data.ljust(room - 1, b"\0")


def alias(target):
    """An alias record, version 2. Big endian."""
    name, folder = target.parts[-1], target.parts[-2]
    # The Alias Manager counts seconds of local time.
    volume_born, born = (int(t) - MAC_EPOCH + time.localtime(t).tm_gmtoff for t in (target.volume_born, target.born))
    head = struct.pack(">h28sI2sHI", 0, pascal(target.volume, 28), volume_born, b"H+", 0, target.ids[-2])
    head += struct.pack(">64sII4s4s", pascal(name, 64), target.ids[-1], born, b"", b"")
    head += struct.pack(">hhI2s10s", -1, -1, 0, b"", b"")

    def wide(text):
        return struct.pack(">H", len(text)) + text.encode("utf-16-be")

    tags = {
        0: folder.encode(),
        1: struct.pack(f">{len(target.parts) - 1}I", *target.ids[-2:0:-1]),
        2: ":".join((target.volume, *target.parts)).encode(),
        14: wide(name),
        15: wide(target.volume),
        18: "/".join(("", *target.parts)).encode(),
        19: target.root.encode(),
    }
    body = b"".join(struct.pack(">hH", tag, len(data)) + data + b"\0" * (len(data) % 2) for tag, data in tags.items())
    body += struct.pack(">hH", -1, 0)
    return struct.pack(">4sHH", b"", 8 + len(head) + len(body), 2) + head + body


class Items:
    """The values of a bookmark, one after the other, each on a multiple of four. Little endian."""

    def __init__(self):
        self.data = bytearray(4)

    def add(self, kind, value):
        at = len(self.data)
        self.data += struct.pack("<II", len(value), kind) + value
        self.data += b"\0" * (-len(self.data) % 4)
        return at

    def text(self, value):
        return self.add(0x0101, value.encode())

    def number(self, value):
        return self.add(0x0304, struct.pack("<q", value))

    def date(self, value):
        return self.add(0x0400, struct.pack(">d", value - COCOA_EPOCH))

    def flags(self, *values):
        return self.add(0x0201, struct.pack("<3Q", *values))

    def array(self, offsets):
        return self.add(0x0601, struct.pack(f"<{len(offsets)}I", *offsets))


def bookmark(target):
    items = Items()
    names = [items.text(name) for name in ("Volumes", target.volume, *target.parts)]
    ids = [items.number(i) for i in (os.stat("/Volumes").st_ino, *target.ids)]
    contents = {
        0x1004: items.array(names),
        0x1005: items.array(ids),
        # A plain file, and which of the flags are known.
        0x1010: items.flags(1, 15, 0),
        0x1040: items.date(target.born),
        0x2002: items.text(target.root),
        0x2005: items.add(0x0901, f"file://{target.root}/".encode()),
        0x2010: names[1],
        0x2011: items.text(target.uuid),
        0x2012: items.number(target.volume_size),
        0x2013: items.date(target.volume_born),
        # The volume as it is while it is built: local, not shown by Finder, ejectable, removable, a disk image. Then
        # which of the flags are known. Finder finds the picture by the numbers of volume and file, not by these.
        0x2020: items.flags(0x100000265, 0x1000013EF, 0),
        # The folder is the last but one of the names.
        0xC001: items.add(0x0303, struct.pack("<i", len(names) - 2)),
    }
    struct.pack_into("<I", items.data, 0, len(items.data))
    table = b"".join(struct.pack("<III", key, at, 0) for key, at in sorted(contents.items()))
    table = struct.pack("<IIIII", 12 + len(table), 0xFFFFFFFE, 1, 0, len(contents)) + table
    data = bytes(items.data) + table
    return struct.pack("<4sIII48x", b"book", 64 + len(data), 0x10050000, 64) + data

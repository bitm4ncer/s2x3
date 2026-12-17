"""Read files from a PS2 disc image and members from EA BIGF archives, by range.

Nothing here keeps a whole archive in memory: the music archives are several
hundred megabytes.
"""

from __future__ import annotations

import struct
from pathlib import Path
from typing import BinaryIO, Iterator

SECTOR = 2048


class FormatError(ValueError):
    pass


def _directory(image: BinaryIO, sector: int, size: int) -> Iterator[tuple[str, int, int, bool]]:
    image.seek(sector * SECTOR)
    data = image.read(size)
    pos = 0
    while pos < len(data):
        length = data[pos]
        if length == 0:
            pos = (pos // SECTOR + 1) * SECTOR
            continue
        extent, = struct.unpack_from("<I", data, pos + 2)
        file_size, = struct.unpack_from("<I", data, pos + 10)
        name = data[pos + 33:pos + 33 + data[pos + 32]].decode("ascii", "replace").split(";")[0]
        yield name, extent, file_size, bool(data[pos + 25] & 2)
        pos += length


def locate(image: BinaryIO, path: str) -> tuple[int, int]:
    """Byte offset and size of `path` (`DATA/AUDIO/MUSIC.BIG`) in the image."""
    image.seek(16 * SECTOR)
    pvd = image.read(SECTOR)
    if len(pvd) != SECTOR or pvd[0] != 1 or pvd[1:6] != b"CD001":
        raise FormatError("not an ISO9660 image")
    sector, = struct.unpack_from("<I", pvd, 158)
    size, = struct.unpack_from("<I", pvd, 166)
    parts = path.replace("\\", "/").upper().strip("/").split("/")
    for index, part in enumerate(parts):
        match = next((e for e in _directory(image, sector, size) if e[0] == part), None)
        if match is None or match[3] != (index < len(parts) - 1):
            raise FormatError(f"{path}: not on the disc")
        _, sector, size, _ = match
    return sector * SECTOR, size


def read_file(iso: Path, path: str, limit: int = 1 << 20) -> bytes:
    with iso.open("rb") as image:
        offset, size = locate(image, path)
        if size > limit:
            raise FormatError(f"{path}: {size} bytes, more than expected")
        image.seek(offset)
        return image.read(size)


class Big:
    """The index of a BIGF archive that starts at `base` of an open file."""

    def __init__(self, image: BinaryIO, base: int, size: int):
        image.seek(base)
        head = image.read(16)
        if head[:4] != b"BIGF":
            raise FormatError("not a BIGF archive")
        self.count, self.header_size = struct.unpack_from(">II", head, 8)
        if self.count > 4096 or not 16 <= self.header_size <= min(size, 1 << 20):
            raise FormatError("BIGF header out of range")
        image.seek(base)
        self.header = image.read(self.header_size)
        self.base, self.size = base, size
        self.members: list[tuple[str, int, int]] = []
        pos = 16
        for _ in range(self.count):
            offset, length = struct.unpack_from(">II", self.header, pos)
            end = self.header.index(b"\0", pos + 8)
            if offset + length > size:
                raise FormatError("BIGF member outside the archive")
            self.members.append((self.header[pos + 8:end].decode("ascii"), offset, length))
            pos = end + 1
        self.trailer = self.header[pos:]

    def find(self, name: str) -> tuple[int, int]:
        """Offset in the file (not in the archive) and size of the member called `name`."""
        wanted = name.lower()
        for member, offset, length in self.members:
            if member.lower().replace("/", "\\").rsplit("\\", 1)[-1] == wanted:
                return self.base + offset, length
        raise FormatError(f"{name}: not in the archive")


def copy_range(src: BinaryIO, offset: int, size: int, dst: BinaryIO) -> None:
    src.seek(offset)
    while size:
        chunk = src.read(min(size, 1 << 22))
        if not chunk:
            raise FormatError("disc image ends inside a file")
        dst.write(chunk)
        size -= len(chunk)


def extend_big(image: BinaryIO, big: Big, out: BinaryIO, added: list[tuple[str, object]],
               align: int = 0x800) -> None:
    """Write `big` to `out` with members added.

    `added` is `(name, data)` with `data` either bytes or `(file, offset, size)`.
    The original members keep their offsets; those the longer index would
    overwrite move to the end.
    """
    names = b"".join(n.encode("ascii") + b"\0" for n, _ in added)
    header_size = big.header_size + 8 * len(added) + len(names)
    entries = [[name, offset, length] for name, offset, length in big.members]
    copy_range(image, big.base, big.size, out)
    end = big.size

    def append(write) -> int:
        nonlocal end
        end += -end % align
        out.seek(end)
        start = end
        end += write()
        return start

    for entry in entries:
        _, offset, length = entry
        if length and offset < header_size:
            def moved(offset=offset, length=length) -> int:
                copy_range(image, big.base + offset, length, out)
                return length
            entry[1] = append(moved)
    for name, data in added:
        if isinstance(data, (bytes, bytearray)):
            def blob(data=data) -> int:
                out.write(data)
                return len(data)
            entries.append([name, append(blob), len(data)])
        else:
            src, offset, length = data
            def ranged(src=src, offset=offset, length=length) -> int:
                copy_range(src, offset, length, out)
                return length
            entries.append([name, append(ranged), length])
    out.seek(end)
    out.write(bytes(-end % align))
    end += -end % align
    table = b"".join(struct.pack(">II", o, s) + n.encode("ascii") + b"\0" for n, o, s in entries)
    header = b"BIGF" + struct.pack("<I", end) + struct.pack(">II", len(entries), header_size) + table + big.trailer
    if len(header) != header_size:
        raise FormatError("BIGF index size mismatch")
    out.seek(0)
    out.write(header)

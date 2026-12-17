"""Files of an ISO 9660 disc image, read in place (the same reader as
`tricky-music/tools/disc.py`: each plugin folder stands alone)."""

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

"""EA `SHPS` texture files (`.SSH`): the 8-bit images with a 256 colour palette
that both games keep their HUD pictures in.

A file is `SHPS`, its size, the number of images, a four character id and a
directory of (name, offset). An image is a 16 byte header (type 2 in the low
byte of the first word and the distance to the next block in the upper
three, then width and height as u16), `width * height` palette indices and a
palette block (type 0x21, same header, up to 256 RGBA entries; alpha 0x80 is
opaque).

SSX 3 stores its palettes in the PlayStation 2's CSM1 order (entries 8..15
and 16..23 of every 32 swapped); SSX Tricky's HUD files store them in plain
order.
"""

from __future__ import annotations

import struct


class FormatError(ValueError):
    pass


def csm1(index: int) -> int:
    """Where colour `index` sits in a palette stored in CSM1 order."""
    return (index & ~0x18) | ((index & 8) << 1) | ((index & 16) >> 1)


class Image:
    def __init__(self, data: bytearray, offset: int, swapped: bool):
        kind = data[offset]
        if kind != 2:
            raise FormatError(f"image type {kind:#x}: only 8-bit images are read")
        self.data = data
        self.width, self.height = struct.unpack_from("<HH", data, offset + 4)
        self.pixels = offset + 16
        block = offset + (struct.unpack_from("<I", data, offset)[0] >> 8)
        if data[block] != 0x21:
            raise FormatError(f"palette type {data[block]:#x}")
        count = struct.unpack_from("<H", data, block + 4)[0]
        stored = [tuple(data[block + 16 + 4 * i: block + 20 + 4 * i]) for i in range(count)]
        stored += [(0, 0, 0, 0)] * (256 - count)
        #: colour of pixel value `i`: (r, g, b, a) with a in 0..255
        self.palette = [self._rgba(stored[csm1(i) if swapped else i]) for i in range(256)]
        #: pixel values that have a stored colour
        self.usable = [i for i in range(256) if (csm1(i) if swapped else i) < count]

    @staticmethod
    def _rgba(entry: tuple[int, ...]) -> tuple[int, int, int, int]:
        return entry[0], entry[1], entry[2], min(255, entry[3] * 2)

    def get(self, x: int, y: int) -> int:
        return self.data[self.pixels + y * self.width + x]

    def put(self, x: int, y: int, value: int) -> None:
        self.data[self.pixels + y * self.width + x] = value

    def rgba(self, x: int, y: int) -> tuple[int, int, int, int]:
        return self.palette[self.get(x, y)]

    def nearest(self, colour: tuple[int, int, int, int]) -> int:
        """The pixel value whose colour is closest; a see-through pixel only
        asks for a see-through colour."""
        r, g, b, a = colour
        best, best_d = self.usable[0], None
        for i in self.usable:
            pr, pg, pb, pa = self.palette[i]
            d = 3 * (pa - a) ** 2
            if a > 8:
                d += (pr - r) ** 2 + (pg - g) ** 2 + (pb - b) ** 2
            if best_d is None or d < best_d:
                best, best_d = i, d
        return best


def images(data: bytearray, swapped: bool) -> dict[str, Image]:
    if data[:4] != b"SHPS":
        raise FormatError("not a SHPS file")
    count = struct.unpack_from("<I", data, 8)[0]
    out = {}
    for i in range(count):
        name, offset = struct.unpack_from("<4sI", data, 16 + 8 * i)
        out[name.decode("ascii").strip()] = Image(data, offset, swapped)
    return out


def bounds(image: Image, box: tuple[int, int, int, int]) -> tuple[int, int, int, int]:
    """The smallest rectangle inside `box` (x0, y0, x1, y1) that holds every
    pixel that is not see-through."""
    xs, ys = [], []
    for y in range(box[1], box[3]):
        for x in range(box[0], box[2]):
            if image.rgba(x, y)[3] > 8:
                xs.append(x)
                ys.append(y)
    if not xs:
        raise FormatError(f"nothing drawn in {box}")
    return min(xs), min(ys), max(xs) + 1, max(ys) + 1

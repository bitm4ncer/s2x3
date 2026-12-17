"""EA `FNTS` font files (`.SFN`), as SSX Tricky and SSX 3 keep them.

A file is `FNTS`, a size, a layout number (200 in Tricky, 304 in SSX 3), the
number of glyphs, two words (9, 1), the line height (the byte at 0x13) and
three offsets: the glyph table, the kerning table and the image.

A glyph is 12 bytes: character code (u16), width, height (u8), its place in
the image (u16 x, y), the advance (u8), the offsets of the picture from the
pen (i8 x, y) and a spare byte.

The image is one block: a 16 byte header (type 1 and the distance to the
next block, then width and height as u16) and `width * height / 2` bytes, a
pixel a nibble (low nibble first), 0 clear to 15 solid. SSX 3's files add a
16 grey palette after it; Tricky's do not, and SSX 3 reads those as well.

Kerning: a count (u32), then in layout 200 eight bytes a pair (left, right,
adjust as i16, spare) and in layout 304 four (left as u16, adjust as i8,
right as u8).

SSX 3 reads Tricky's layout as it is, so that is the one written here.
"""

from __future__ import annotations

import struct
from dataclasses import dataclass


class FormatError(ValueError):
    pass


@dataclass
class Glyph:
    code: int
    advance: int
    dx: int
    dy: int
    #: rows of coverage values 0..15
    rows: list[list[int]]

    @property
    def width(self) -> int:
        return len(self.rows[0]) if self.rows else 0

    @property
    def height(self) -> int:
        return len(self.rows)


@dataclass
class Font:
    line: int
    glyphs: dict[int, Glyph]
    #: (left, right) -> adjust
    kerning: dict[tuple[int, int], int]

    def cap_height(self) -> int:
        return self.glyphs[ord("H")].height


def read(data: bytes) -> Font:
    if data[:4] != b"FNTS":
        raise FormatError("not a font file")
    layout, count = struct.unpack_from("<HH", data, 8)
    table, kern, image = struct.unpack_from("<III", data, 0x14)
    if data[image] != 1:
        raise FormatError(f"font image type {data[image]:#x}: only 4-bit images are read")
    width, height = struct.unpack_from("<HH", data, image + 4)
    pixels = image + 16

    def at(x: int, y: int) -> int:
        if x >= width or y >= height:
            return 0
        byte = data[pixels + (y * width + x) // 2]
        return byte >> 4 if x & 1 else byte & 15

    glyphs = {}
    for i in range(count):
        code, w, h, u, v, advance, dx, dy, _ = struct.unpack_from("<HBBHHBbbB", data, table + 12 * i)
        glyphs[code] = Glyph(code, advance, dx, dy, [[at(u + x, v + y) for x in range(w)] for y in range(h)])
    kerning = {}
    if kern:
        pairs = struct.unpack_from("<I", data, kern)[0]
        for i in range(pairs):
            if layout == 200:
                left, right, adjust, _ = struct.unpack_from("<HHhH", data, kern + 4 + 8 * i)
            else:
                left, adjust, right = struct.unpack_from("<HbB", data, kern + 4 + 4 * i)
            kerning[(left, right)] = adjust
    return Font(data[0x13], glyphs, kerning)


#: The image's widths to try; its height is whatever the glyphs need.
WIDTHS = (256, 512)
MAX_HEIGHT = 256


def _pack(glyphs: list[Glyph], width: int) -> tuple[dict[int, tuple[int, int]], int]:
    """Glyphs in rows, one clear pixel apart; the few far taller than the
    rest stand in a column of their own on the left."""
    heights = sorted(g.height for g in glyphs)
    tall = 2 * heights[len(heights) // 2] + 8
    placed, y, column = {}, 1, 0
    for g in glyphs:
        if g.height > tall:
            placed[g.code] = (1, y)
            y, column = y + g.height + 1, max(column, g.width + 1)
    bottom = y
    x0 = 1 + column
    x, y, row = x0, 1, 0
    for g in sorted((g for g in glyphs if g.height <= tall), key=lambda g: -g.height):
        if x + g.width + 1 > width:
            x, y, row = x0, y + row + 1, 0
        placed[g.code] = (x, y)
        x, row = x + g.width + 1, max(row, g.height)
    return placed, (max(bottom, y + row + 1) + 7) // 8 * 8


def write(font: Font) -> bytes:
    """The font in Tricky's layout."""
    glyphs = [font.glyphs[code] for code in sorted(font.glyphs)]
    for WIDTH in WIDTHS:
        placed, height = _pack(glyphs, WIDTH)
        if height <= MAX_HEIGHT:
            break
    else:
        raise FormatError(f"the font's glyphs need {height} rows, more than {MAX_HEIGHT}")
    image = bytearray(WIDTH * height // 2)
    for g in glyphs:
        gx, gy = placed[g.code]
        for dy, line in enumerate(g.rows):
            for dx, value in enumerate(line):
                at = (gy + dy) * WIDTH + gx + dx
                image[at // 2] |= (value & 15) << (4 if at & 1 else 0)
    table_at = 0x20
    image_at = table_at + 12 * len(glyphs)
    kern_at = image_at + 16 + len(image)
    out = bytearray(struct.pack("<4sIHHHHBBBBIII", b"FNTS", kern_at, 200, len(glyphs), 9, 1, 0, 0, 0, font.line,
                                table_at, kern_at, image_at))
    for g in glyphs:
        gx, gy = placed[g.code]
        if not (g.width < 256 and g.height < 256 and 0 <= g.advance < 256):
            raise FormatError(f"glyph {g.code:#x} is too large for the font file")
        out += struct.pack("<HBBHHBbbB", g.code, g.width, g.height, gx, gy, g.advance, g.dx, g.dy, 0)
    out += struct.pack("<IHH8x", 1, WIDTH, height) + image
    pairs = sorted((pair, adjust) for pair, adjust in font.kerning.items()
                   if pair[0] in font.glyphs and pair[1] in font.glyphs)
    out += struct.pack("<I", len(pairs))
    for (left, right), adjust in pairs:
        out += struct.pack("<HHhH", left, right, adjust, 0)
    return bytes(out)


def scaled(rows: list[list[int]], width: int, height: int) -> list[list[int]]:
    """A picture of coverage values at another size (area sampling going
    down, bilinear going up)."""
    h0, w0 = len(rows), len(rows[0]) if rows else 0
    if not h0 or not w0 or width <= 0 or height <= 0:
        return [[0] * max(width, 0) for _ in range(max(height, 0))]

    def sample(fx: float, fy: float) -> float:
        fx, fy = min(max(fx, 0.0), w0 - 1.0), min(max(fy, 0.0), h0 - 1.0)
        x0, y0 = int(fx), int(fy)
        x1, y1 = min(x0 + 1, w0 - 1), min(y0 + 1, h0 - 1)
        tx, ty = fx - x0, fy - y0
        top = rows[y0][x0] * (1 - tx) + rows[y0][x1] * tx
        bottom = rows[y1][x0] * (1 - tx) + rows[y1][x1] * tx
        return top * (1 - ty) + bottom * ty

    sx, sy = w0 / width, h0 / height
    taps = max(1, int(max(sx, sy) + 0.999))
    out = []
    for y in range(height):
        line = []
        for x in range(width):
            total = 0.0
            for j in range(taps):
                for i in range(taps):
                    total += sample((x + (i + 0.5) / taps) * sx - 0.5, (y + (j + 0.5) / taps) * sy - 0.5)
            line.append(total / (taps * taps))
        out.append(line)
    return out


def slanted(rows: list[list[float]], slant: float) -> list[list[float]]:
    """The picture leaning to the right: its top row moved `slant` pixels a
    row further than its bottom row."""
    height = len(rows)
    if not height:
        return rows
    width = len(rows[0])
    extra = int(slant * height + 0.999)
    out = []
    for y, line in enumerate(rows):
        shift = slant * (height - 1 - y)
        whole, part = int(shift), shift - int(shift)
        new = [0.0] * (width + extra)
        for x, value in enumerate(line):
            new[x + whole] += value * (1 - part)
            if x + whole + 1 < width + extra:
                new[x + whole + 1] += value * part
        out.append(new)
    return out


def merged(first: Font, rest: Font, slant: float = 0.22) -> Font:
    """`first`, with the glyphs it lacks taken from `rest`: brought to
    `first`'s size and leaning like it."""
    scale = first.cap_height() / rest.cap_height()
    glyphs = dict(first.glyphs)
    for code, g in rest.glyphs.items():
        if code in glyphs:
            continue
        if g.height > 3 * rest.cap_height():
            glyphs[code] = g  # a picture, not a letter: as it is
            continue
        w, h = max(1, round(g.width * scale)), max(1, round(g.height * scale))
        rows = slanted(scaled(g.rows, w, h), slant) if g.rows and g.width else []
        # A little bolder: Tricky's letters are heavy.
        rows = [[v + 0.6 * (line[x - 1] if x else 0.0) for x, v in enumerate(line)] for line in rows]
        rows = [[min(15, max(0, round(v))) for v in line] for line in rows]
        glyphs[code] = Glyph(code, max(1, round(g.advance * scale)), round(g.dx * scale), round(g.dy * scale), rows)
    kerning = dict(first.kerning)
    for (left, right), adjust in rest.kerning.items():
        if left not in first.glyphs and right not in first.glyphs:
            kerning[(left, right)] = round(adjust * scale)
    return Font(first.line, glyphs, kerning)


def text_rows(font: Font, text: str) -> list[list[int]]:
    """A line of text as one picture of coverage values, cut to what is drawn."""
    pen, parts, previous = 0, [], None
    for ch in text:
        g = font.glyphs.get(ord(ch))
        if g is None:
            raise FormatError(f"the font has no {ch!r}")
        pen += font.kerning.get((previous, g.code), 0) if previous is not None else 0
        parts.append((pen + g.dx, g.dy, g))
        pen += g.advance
        previous = g.code
    drawn = [(x, y, g) for x, y, g in parts if g.width and g.height]
    if not drawn:
        return []
    x0 = min(x for x, _, _ in drawn)
    y0 = min(y for _, y, _ in drawn)
    x1 = max(x + g.width for x, _, g in drawn)
    y1 = max(y + g.height for _, y, g in drawn)
    rows = [[0] * (x1 - x0) for _ in range(y1 - y0)]
    for x, y, g in drawn:
        for dy, line in enumerate(g.rows):
            for dx, value in enumerate(line):
                at = rows[y - y0 + dy]
                at[x - x0 + dx] = max(at[x - x0 + dx], value)
    return rows


#: Clear pixels kept between a lettering's rim and the edge of its box.
EDGE = 1


def fit(font: Font, text: str, width: int, height: int, rim: int, squeeze: float = 1.0) -> float:
    """The largest scale at which `text` fits `width` x `height` with `rim`
    pixels around it and one clear pixel around that, its width times
    `squeeze`. The clear pixel is what a filtered, enlarged picture needs
    for its rim to fade out: a rim that reaches the box's edge is cut off
    there in a straight line."""
    rows = text_rows(font, text)
    rim += EDGE
    return min((width - 2 * rim) / (len(rows[0]) * squeeze), (height - 2 * rim) / len(rows))


def lettering(font: Font, text: str, width: int, height: int, rim: int, scale: float,
              squeeze: float = 1.0, side: int = 0, shadow: bool = False) -> tuple[list[list[float]], list[list[float]]]:
    """`text` at `scale` in `width` x `height`, in the middle or against its
    left (`side` -1) or right (1) edge: how much of each pixel the letters
    cover and how much the rim around them does (0..1 each). With `shadow`
    the rim is the letters once more, `rim` pixels down and to the right, as
    the font's own letters have it, and not a line around them."""
    rows = text_rows(font, text)
    w = max(1, min(width, int(len(rows[0]) * scale * squeeze)))
    h = max(1, min(height, int(len(rows) * scale)))
    # Enlarged letters are soft: a steeper edge makes them crisp again.
    steep = max(1.0, min(scale, 3.0))
    small = [[min(1.0, max(0.0, (v / 15.0 - 0.5) * steep + 0.5)) for v in line] for line in scaled(rows, w, h)]
    left = [rim + EDGE, (width - w) // 2, width - w - rim - EDGE][side + 1]
    left, top = max(0, min(width - w, left)), (height - h) // 2
    cover = [[0.0] * width for _ in range(height)]
    for y in range(h):
        for x in range(w):
            cover[top + y][left + x] = small[y][x]
    around = [[0.0] * width for _ in range(height)]
    reach = [(dx, dy) for dy in range(-rim, rim + 1) for dx in range(-rim, rim + 1) if dx * dx + dy * dy <= rim * rim + 1]
    if shadow:
        reach = [(-d, -d) for d in range(rim + 1)]
    for y in range(height):
        for x in range(width):
            best = 0.0
            for dx, dy in reach:
                if 0 <= x + dx < width and 0 <= y + dy < height:
                    best = max(best, cover[y + dy][x + dx])
            around[y][x] = best
    return cover, around

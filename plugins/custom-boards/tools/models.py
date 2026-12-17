"""SSX 3's board models (PS2 `.mpf` in `DATA/CHAR/MDLPS2.BIG`), read far
enough to put a design on any board shape: triangles with positions, texture
coordinates and normals.

Worked out from the user's own disc (see the plugin README):

- A model file starts with a table of its levels of detail (`<name>_H`,
  `_M`, `_L`, `_Shdw`); each level's data is RefPack-packed. The first level
  (`_H`) is the one the equip screen and races show.
- A level is VIF data. A batch is a header (`UNPACK V4-32`, cmd 0x6c) whose
  word 4 is the number of triangle strips and words 8, 12, ... their lengths,
  then the vertices: texture coordinates (`V4-16`, 0x6d: u, v in 1/32 texel,
  two words of GS registers), normals (`V3-16`, 0x79, 1/4096) and positions
  (`V3-32`, 0x78, floats; x along the board, nose at +x, y across, z up).
  `V4-8` batches (0x6e) after them are the board's flex targets.
"""

from __future__ import annotations

import re
import struct
from dataclasses import dataclass

from boards import FormatError, refpack_decode

#: Texture coordinates are in 1/32 texel (4096 for a 128-texel texture).
UV_SCALE = 32


@dataclass
class Vertex:
    pos: tuple[float, float, float]
    normal: tuple[float, float, float]
    uv: tuple[float, float]   # texels


Triangle = tuple[Vertex, Vertex, Vertex]


def levels(data: bytes) -> list[bytes]:
    """The model's levels of detail, unpacked, highest first.

    Header: u16 level count at 4, u32 header size at 8; per level 0x60
    bytes from 0xc: its name (16 bytes), then its offset after the header."""
    try:
        count = struct.unpack_from("<H", data, 4)[0]
        base = struct.unpack_from("<I", data, 8)[0]
        starts = [base + struct.unpack_from("<I", data, 0x1C + 0x60 * i)[0] for i in range(count)]
    except struct.error as e:
        raise FormatError("the model header is cut short") from e
    if not 0 < count <= 8:
        raise FormatError("not a model file")
    out = []
    for a, b in zip(starts, starts[1:] + [len(data)]):
        if not 0 <= a < b <= len(data) or data[a + 1] != 0xFB:
            raise FormatError("a model level is not where the header says")
        out.append(refpack_decode(data[a:b]))
    return out


def _unpacks(h: bytes):
    o = 0
    while o + 4 <= len(h):
        imm, num, cmd = struct.unpack_from("<HBB", h, o)
        if cmd in (0x6c, 0x6d, 0x6e, 0x78, 0x79) and 0 < num and imm & 0x8000:
            vn, vl = (cmd >> 2) & 3, cmd & 3
            size = ((vn + 1) * (4 >> vl) * num + 3) & ~3
            if o + 4 + size > len(h):
                return
            yield cmd, num, o + 4
            o += 4 + size
        else:
            o += 4


def triangles(level: bytes) -> list[Triangle]:
    """The level's triangles (strips unrolled; degenerate ones dropped)."""
    tris: list[Triangle] = []
    strips: list[int] | None = None
    uv = normals = None
    for cmd, num, at in _unpacks(level):
        if cmd == 0x6c:
            words = struct.unpack_from(f"<{num * 4}I", level, at)
            count = words[4]
            strips = [words[8 + 4 * k] for k in range(count)] if 8 + 4 * (count - 1) < len(words) else None
            uv = normals = None
        elif cmd == 0x6d:
            uv = [struct.unpack_from("<2H", level, at + 8 * i) for i in range(num)]
        elif cmd == 0x79:
            normals = [struct.unpack_from("<3h", level, at + 6 * i) for i in range(num)]
        elif cmd == 0x78 and uv is not None and len(uv) == num:
            pos = [struct.unpack_from("<3f", level, at + 12 * i) for i in range(num)]
            nrm = normals if normals is not None and len(normals) == num else [(0, 0, 4096)] * num
            verts = [Vertex(p, tuple(c / 4096 for c in n), (u / UV_SCALE, v / UV_SCALE))
                     for p, n, (u, v) in zip(pos, nrm, uv)]
            runs = strips if strips and sum(strips) == num else [num]
            start = 0
            for length in runs:
                run = verts[start:start + length]
                start += length
                for i in range(len(run) - 2):
                    t = (run[i], run[i + 1], run[i + 2])
                    a, b, c = (v.pos for v in t)
                    if a == b or b == c or a == c:
                        continue
                    tris.append(t)
            uv = normals = None
    if not tris:
        raise FormatError("the model has no triangles")
    return tris


def model_triangles(data: bytes) -> list[Triangle]:
    """The highest level of detail of a model file."""
    return triangles(levels(data)[0])


# ── putting a design on a model ──────────────────────────────────────────────

#: The board shapes a design can have: the letter of their textures
#: (`<rider>_bord_<letter>NN.ssh`) and a name for people. SSX3000 (L) is a
#: machine of many parts, not a deck to draw on; it is not offered.
SHAPES = {
    "standard": ("A", "Standard"),
    "skate": ("C", "Skateboard"),
    "surf": ("H", "Surfboard"),
    "cardboard": ("I", "Cardboard"),
    "snowskate": ("J", "Snowskate"),
}
#: Surfboards: some riders use model M, a mirror of H; same texture letter.
SIZE = 128
TOP, BASE, HARDWARE, EDGE = 1, 2, 3, 4


def _normal_z(t: Triangle) -> float:
    return sum(v.normal[2] for v in t) / 3


def _area(t: Triangle) -> float:
    (ax, ay, _), (bx, by, _), (cx, cy, _) = (v.pos for v in t)
    return abs((bx - ax) * (cy - ay) - (cx - ax) * (by - ay)) / 2


@dataclass
class Shape:
    """A board model as a design sees it: the deck's faces and the rest."""
    deck: list[Triangle]
    hardware: list[Triangle]
    sign: int                      # +1: nose at +x
    f_range: tuple[float, float]   # along (nose direction), model units
    l_range: tuple[float, float]   # across

    @classmethod
    def of(cls, first: list[Triangle], second: list[Triangle]) -> "Shape":
        """The deck is the model with the larger face area; the other one is
        the bindings (standard) or a stand-in of one triangle."""
        def face_area(ts):
            return sum(_area(t) for t in ts if abs(_normal_z(t)) > 0.5)
        deck, hardware = (first, second) if face_area(first) >= face_area(second) else (second, first)
        faces = [t for t in deck if abs(_normal_z(t)) > 0.5]
        xs = [v.pos[0] for t in faces for v in t]
        sign = 1 if max(xs) >= -min(xs) - 0.5 else -1
        fs = [sign * v.pos[0] for t in faces for v in t]
        ls = [sign * v.pos[1] for t in faces for v in t]
        return cls(deck, hardware if len(hardware) > 4 else [], sign, (min(fs), max(fs)), (min(ls), max(ls)))

    @property
    def length(self) -> float:
        return self.f_range[1] - self.f_range[0]

    @property
    def width(self) -> float:
        return self.l_range[1] - self.l_range[0]

    def design_point(self, x: float, y: float, side: int) -> tuple[float, float]:
        """Model (x, y) -> (a, b) in a face picture: a along from the nose,
        b across from the top edge, each 0..1, the face seen from its side."""
        f, l = self.sign * x, self.sign * y
        a = (self.f_range[1] - f) / self.length
        b = (l - self.l_range[0]) / self.width
        return a, (b if side == TOP else 1 - b)

    def side_of(self, t: Triangle) -> int:
        """TOP, BASE, or EDGE for the deck's rims (they take the top's
        colours where they meet it)."""
        nz = _normal_z(t)
        return TOP if nz > 0.5 else BASE if nz < -0.5 else EDGE

    def outline(self) -> list[list[float]]:
        """The top face's outline in (a, b), the largest closed loop of the
        top triangles' boundary edges."""
        count: dict[tuple, int] = {}
        for t in self.deck:
            if self.side_of(t) != TOP:
                continue
            pts = [tuple(round(c, 4) for c in self.design_point(v.pos[0], v.pos[1], TOP)) for v in t]
            for i in range(3):
                e = tuple(sorted((pts[i], pts[(i + 1) % 3])))
                count[e] = count.get(e, 0) + 1
        nexts: dict[tuple, list[tuple]] = {}
        for (a, b), n in count.items():
            if n == 1:
                nexts.setdefault(a, []).append(b)
                nexts.setdefault(b, []).append(a)
        loops, seen = [], set()
        for start in nexts:
            if start in seen:
                continue
            loop, prev, cur = [start], None, start
            seen.add(start)
            while True:
                options = [p for p in nexts[cur] if p != prev and (p not in seen or p == start)]
                if not options or options[0] == start:
                    break
                prev, cur = cur, options[0]
                seen.add(cur)
                loop.append(cur)
            if len(loop) > 2:
                loops.append(loop)

        def area(loop):
            return abs(sum(x0 * y1 - x1 * y0 for (x0, y0), (x1, y1) in zip(loop, loop[1:] + loop[:1]))) / 2
        best = max(loops, key=area) if loops else [(0, 0), (1, 0), (1, 1), (0, 1)]
        return [[round(a, 4), round(b, 4)] for a, b in best]

    def preview(self) -> dict:
        """What the editor needs: proportions, outline and the triangles for
        its 3D view. Deck vertices carry where they sit on the face picture
        (side 1 top, 2 base; rims use the top); hardware vertices carry
        their texels in the board texture."""
        deck = []
        for t in self.deck:
            side = self.side_of(t)
            face = BASE if side == BASE else TOP
            deck.append([round(c, 4) for v in t
                         for c in (*v.pos, *self.design_point(v.pos[0], v.pos[1], face), face)])
        hardware = [[round(c, 3) for v in t for c in (*v.pos, v.uv[0] / SIZE, v.uv[1] / SIZE)]
                    for t in self.hardware]
        return {"length": round(self.length, 2), "width": round(self.width, 2), "outline": self.outline(),
                "texels": self.texels(), "deck": deck, "hardware": hardware}

    def texels(self) -> list[int]:
        """Texels the top face has along and across: the texture's own
        resolution on this model (area-weighted over the top triangles)."""
        da = dl = total = 0.0
        for t in self.deck:
            if self.side_of(t) != TOP:
                continue
            (f0, l0), (f1, l1), (f2, l2) = ((self.sign * v.pos[0], self.sign * v.pos[1]) for v in t)
            det = (f1 - f0) * (l2 - l0) - (f2 - f0) * (l1 - l0)
            if abs(det) < 1e-9:
                continue
            (u0, v0), (u1, v1), (u2, v2) = (v.uv for v in t)
            # d(uv)/df and d(uv)/dl from the triangle's two edges
            duf = ((u1 - u0) * (l2 - l0) - (u2 - u0) * (l1 - l0)) / det
            dvf = ((v1 - v0) * (l2 - l0) - (v2 - v0) * (l1 - l0)) / det
            dul = ((u2 - u0) * (f1 - f0) - (u1 - u0) * (f2 - f0)) / det
            dvl = ((v2 - v0) * (f1 - f0) - (v1 - v0) * (f2 - f0)) / det
            w = abs(det) / 2
            da += w * (duf * duf + dvf * dvf) ** 0.5
            dl += w * (dul * dul + dvl * dvl) ** 0.5
            total += w
        if not total:
            return [SIZE, SIZE // 3]
        return [max(8, round(self.length * da / total)), max(4, round(self.width * dl / total))]


def _texels(t: Triangle):
    """Texel centres inside the triangle's texture area, with barycentrics."""
    (u0, v0), (u1, v1), (u2, v2) = (v.uv for v in t)
    det = (v1 - v2) * (u0 - u2) + (u2 - u1) * (v0 - v2)
    if abs(det) < 1e-9:
        return
    lo_u, hi_u = max(0, int(min(u0, u1, u2))), min(SIZE - 1, int(max(u0, u1, u2)))
    lo_v, hi_v = max(0, int(min(v0, v1, v2))), min(SIZE - 1, int(max(v0, v1, v2)))
    for ty in range(lo_v, hi_v + 1):
        for tx in range(lo_u, hi_u + 1):
            px, py = tx + 0.5, ty + 0.5
            w0 = ((v1 - v2) * (px - u2) + (u2 - u1) * (py - v2)) / det
            w1 = ((v2 - v0) * (px - u2) + (u0 - u2) * (py - v2)) / det
            w2 = 1 - w0 - w1
            if w0 >= -1e-6 and w1 >= -1e-6 and w2 >= -1e-6:
                yield tx, ty, (w0, w1, w2), det


@dataclass
class Picture:
    """A face as the editor exports it: lying, nose left, RGBA rows."""
    width: int
    height: int
    rgba: bytes

    def at(self, a: float, b: float) -> tuple[int, int, int]:
        x = min(self.width - 1, max(0, int(a * self.width)))
        y = min(self.height - 1, max(0, int(b * self.height)))
        i = (y * self.width + x) * 4
        alpha = self.rgba[i + 3] / 255
        return tuple(round(self.rgba[i + k] * alpha) for k in range(3))


def coverage(shape: Shape) -> list[int]:
    """Per texel: TOP, BASE, EDGE, HARDWARE or 0 (nothing)."""
    out = [0] * (SIZE * SIZE)
    for t in shape.hardware:
        for tx, ty, _, _ in _texels(t):
            out[ty * SIZE + tx] = HARDWARE
    for t in sorted(shape.deck, key=lambda t: shape.side_of(t) != EDGE):
        side = shape.side_of(t)
        for tx, ty, _, _ in _texels(t):
            out[ty * SIZE + tx] = side
    return out


SUB = 4  # samples per texel and axis


def faces_layer(shape: Shape, top: Picture, base: Picture) -> dict[int, tuple[int, int, int]]:
    """The design's colour per face texel: each texel averages SUB x SUB
    points of its square, mapped through its triangle onto the picture."""
    out: dict[int, tuple[int, int, int]] = {}
    for t in sorted(shape.deck, key=lambda t: shape.side_of(t) != EDGE):
        side = shape.side_of(t)
        pic = base if side == BASE else top
        side = BASE if side == BASE else TOP
        (u0, v0), (u1, v1), (u2, v2) = (v.uv for v in t)
        xy = [(v.pos[0], v.pos[1]) for v in t]
        for tx, ty, _, det in _texels(t):
            acc = [0, 0, 0]
            for sy in range(SUB):
                for sx in range(SUB):
                    px, py = tx + (sx + 0.5) / SUB, ty + (sy + 0.5) / SUB
                    w0 = ((v1 - v2) * (px - u2) + (u2 - u1) * (py - v2)) / det
                    w1 = ((v2 - v0) * (px - u2) + (u0 - u2) * (py - v2)) / det
                    w2 = 1 - w0 - w1
                    x = w0 * xy[0][0] + w1 * xy[1][0] + w2 * xy[2][0]
                    y = w0 * xy[0][1] + w1 * xy[1][1] + w2 * xy[2][1]
                    c = pic.at(*shape.design_point(x, y, side))
                    for k in range(3):
                        acc[k] += c[k]
            out[ty * SIZE + tx] = tuple(round(v / (SUB * SUB)) for v in acc)
    # Grow one texel into what no triangle uses, so filtering at the faces'
    # edges does not pull in the template's colours.
    cover = coverage(shape)
    grown = dict(out)
    for i, c in out.items():
        x, y = i % SIZE, i // SIZE
        for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            nx, ny = x + dx, y + dy
            j = ny * SIZE + nx
            if 0 <= nx < SIZE and 0 <= ny < SIZE and j not in grown and cover[j] == 0:
                grown[j] = c
    return grown


def tint(rgba: tuple, colour: tuple[int, int, int]) -> tuple:
    """A texel in another colour with its light and shade: its brightness
    picks between black, the colour and white."""
    r, g, b, a = rgba
    lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255
    if lum < 0.5:
        k = lum * 2
        out = tuple(round(c * k) for c in colour)
    else:
        k = lum * 2 - 1
        out = tuple(round(c + (255 - c) * k) for c in colour)
    return out + (a,)


def legacy_picture(face: bytes) -> Picture:
    """A face of the first format (48 x 128 texels, nose up, as seen from
    its side) as a lying picture."""
    from boards import FACE_W
    if len(face) != FACE_W * SIZE * 4:
        raise FormatError("a board face must be 48x128 RGBA")
    out = bytearray(SIZE * FACE_W * 4)
    for y in range(SIZE):          # along: row y of the face is column y lying
        for x in range(FACE_W):    # across: column x is row 47 - x lying
            src = (y * FACE_W + x) * 4
            dst = ((FACE_W - 1 - x) * SIZE + y) * 4
            out[dst:dst + 4] = face[src:src + 4]
    return Picture(SIZE, FACE_W, bytes(out))


def board_texture(template, shape: Shape, layer: dict, bindings: tuple[int, int, int] | None) -> bytes:
    """A custom board's texture: the template's file with the design on the
    deck (`layer`), the hardware tinted if a colour is given, the gloss
    (alpha) of the design the template's most common top-face one. The
    design gets FACE_COLOURS of the palette, the rest of the texture the
    others, so the bindings keep their detail."""
    from boards import FACE_COLOURS, _histogram, median_cut
    cover = coverage(shape)
    rgba = list(template.rgba)
    tops = [rgba[i][3] for i in range(SIZE * SIZE) if cover[i] == TOP]
    hist = _histogram(tops) if tops else {255: 1}
    alpha = max(hist, key=hist.get)
    if bindings:
        for i in range(SIZE * SIZE):
            if cover[i] == HARDWARE:
                rgba[i] = tint(rgba[i], bindings)
    face_pal, face_assign = median_cut(_histogram(layer.values()), FACE_COLOURS)
    rest = [rgba[i] for i in range(SIZE * SIZE) if i not in layer]
    rest_pal, rest_assign = median_cut(_histogram(rest), 256 - len(face_pal)) if rest else ([], {})
    palette = [tuple(c[:3]) + (alpha,) for c in face_pal] + [tuple(c) for c in rest_pal]
    first = len(face_pal)
    indices = [face_assign[layer[i]] if i in layer else first + rest_assign[rgba[i]] for i in range(SIZE * SIZE)]
    palette += [(0, 0, 0, 0)] * (256 - len(palette))
    return template.with_texels(palette, indices)

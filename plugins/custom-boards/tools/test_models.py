"""Tests for models.py on made-up data (no game data)."""
import struct
import unittest

import boards
import models
from models import BASE, TOP, Vertex


def vif(cmd: int, num: int, payload: bytes) -> bytes:
    return struct.pack("<HBB", 0x8000, num, cmd) + payload + b"\0" * (-len(payload) % 4)


def batch(verts, strips):
    """One VIF batch: header with strip lengths, uv, normals, positions."""
    header = [0x8000 + len(verts), 0, 0, 0, len(strips), 0x11, 0x75, len(verts)]
    for n in strips:
        header += [n, 0, 0, 0]
    rows = len(header) // 4
    out = vif(0x6C, rows, struct.pack(f"<{len(header)}I", *header))
    out += vif(0x6D, len(verts), b"".join(struct.pack("<4H", round(u * 32), round(v * 32), 0x11, 0x75) for (_, _, (u, v)) in verts))
    out += vif(0x79, len(verts), b"".join(struct.pack("<3h", *(round(c * 4096) for c in n)) for (_, n, _) in verts))
    out += vif(0x78, len(verts), b"".join(struct.pack("<3f", *p) for (p, _, _) in verts))
    return out


def quad(z, nz, u0, side_v):
    """A 100 x 20 face at height z as a 4-vertex strip, texels u0..u0+40."""
    pts = [(-50, -10), (-50, 10), (50, -10), (50, 10)]
    return [((x, y, z), (0, 0, nz), (u0 + (y + 10) * 2, side_v + (50 - x) * 1.2)) for x, y in pts]


class TriangleTest(unittest.TestCase):
    def test_strips_unroll_and_skip_degenerate(self):
        verts = quad(1, 1, 0, 0) + quad(1, 1, 0, 0)[:3]
        tris = models.triangles(batch(verts, [4, 3]))
        self.assertEqual(len(tris), 3)  # 2 from the first strip, 1 from the second
        self.assertAlmostEqual(tris[0][0].uv[0], 0)
        self.assertEqual(tris[0][0].pos, (-50, -10, 1))

    def test_levels_follow_the_header(self):
        data = bytearray(0x200)
        struct.pack_into("<HHI", data, 4, 2, 0x100, 0x100)
        struct.pack_into("<I", data, 0x1C, 0)
        struct.pack_into("<I", data, 0x1C + 0x60, 0x40)
        data[0x100:0x102] = b"\x10\xfb"
        data[0x140:0x142] = b"\x10\xfb"
        seen = []
        real = models.refpack_decode
        models.refpack_decode = lambda b: seen.append(len(b)) or b"x"
        try:
            self.assertEqual(models.levels(bytes(data)), [b"x", b"x"])
        finally:
            models.refpack_decode = real
        self.assertEqual(seen, [0x40, 0xC0])


def board():
    top = models.triangles(batch(quad(1, 1, 0, 0), [4]))
    base = models.triangles(batch(quad(-1, -1, 60, 0), [4]))
    return models.Shape.of(top + base, [])


class ShapeTest(unittest.TestCase):
    def test_proportions_and_sides(self):
        s = board()
        self.assertEqual((s.length, s.width, s.sign), (100, 20, 1))
        self.assertEqual({s.side_of(t) for t in s.deck}, {TOP, BASE})
        self.assertEqual(s.design_point(50, -10, TOP), (0.0, 0.0))  # nose, first edge
        self.assertEqual(s.design_point(50, -10, BASE), (0.0, 1.0))  # seen from below

    def test_design_lands_on_its_face(self):
        s = board()
        # left (nose) half red, right half blue, on both pictures
        w, h = 20, 4
        px = b"".join(bytes((255, 0, 0, 255) if x < w // 2 else (0, 0, 255, 255)) for _ in range(h) for x in range(w))
        pic = models.Picture(w, h, px)
        layer = models.faces_layer(s, pic, pic)
        # top face: texels u 0..40, v from 0 (x = +50, the nose) to 120
        self.assertEqual(layer[5 * 128 + 20], (255, 0, 0))
        self.assertEqual(layer[110 * 128 + 20], (0, 0, 255))
        # base face too, at u 60..100
        self.assertEqual(layer[5 * 128 + 80], (255, 0, 0))
        cover = models.coverage(s)
        self.assertEqual((cover[5 * 128 + 20], cover[5 * 128 + 80], cover[5 * 128 + 120]), (TOP, BASE, 0))

    def test_outline_is_the_face_edge(self):
        loop = board().outline()
        self.assertEqual(sorted(map(tuple, loop)), [(0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)])

    def test_texels(self):
        self.assertEqual(board().texels(), [120, 40])


class TextureTest(unittest.TestCase):
    def test_design_hardware_and_rest(self):
        from test_boards import make_texture
        template = boards.Texture.parse(make_texture())
        s = board()
        hw = models.triangles(batch(quad(5, 0, 104, 0), [4]))  # a strip at u 104..
        s.hardware = hw
        red = models.Picture(1, 1, bytes((255, 0, 0, 255)))
        layer = models.faces_layer(s, red, red)
        raw = models.board_texture(template, s, layer, (0, 0, 255))
        tex = boards.Texture.parse(raw)
        self.assertEqual(tex.rgba[5 * 128 + 20][:3], (255, 0, 0))   # the design
        face_alpha = tex.rgba[5 * 128 + 20][3]
        self.assertEqual(tex.rgba[5 * 128 + 80][3], face_alpha)     # one gloss on both faces
        r, g, b, _ = tex.rgba[5 * 128 + 110]                          # bindings: blue now
        self.assertTrue(b >= r and b >= g)
        self.assertEqual(tex.rgba[127 * 128 + 127], template.rgba[127 * 128 + 127])  # untouched
        pal_at = 32 + 16 + 128 * 128 + 16
        self.assertLessEqual(max(boards.unpacked(raw)[pal_at:pal_at + 1024]), 128)  # half range


class TintTest(unittest.TestCase):
    def test_keeps_light_and_shade(self):
        c = (40, 140, 255)
        self.assertEqual(models.tint((0, 0, 0, 9), c), (0, 0, 0, 9))
        self.assertEqual(models.tint((255, 255, 255, 9), c), (255, 255, 255, 9))
        mid = models.tint((128, 128, 128, 255), c)
        self.assertTrue(all(abs(a - b) <= 2 for a, b in zip(mid, c + (255,))))


class LegacyTest(unittest.TestCase):
    def test_standing_face_lies_down(self):
        face = bytearray(boards.FACE_W * 128 * 4)
        face[0:4] = bytes((1, 2, 3, 4))  # row 0 (nose), column 0
        pic = models.legacy_picture(bytes(face))
        self.assertEqual((pic.width, pic.height), (128, boards.FACE_W))
        i = ((boards.FACE_W - 1) * 128 + 0) * 4
        self.assertEqual(pic.rgba[i:i + 4], bytes((1, 2, 3, 4)))


if __name__ == "__main__":
    unittest.main()

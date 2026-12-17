"""Tests for boards.py on made-up data (no game data)."""
import struct
import unittest

import boards


def make_db() -> bytes:
    pool = bytearray(b"Starter\0Second\0data/char/x.big|x_bord_A01.ssh\0")
    entries = []
    for rider in (0, 1):
        for ident, parent, cat in ((50, 25, 1), (202, 190, 4), (203, 190, 4), (300, 25, 1)):
            e = bytearray(boards.ENTRY)
            e[0], e[3] = rider, cat
            struct.pack_into("<Hh", e, 4, ident, parent)
            struct.pack_into("<I", e, 0x14, 1 if ident == 202 else 9)
            struct.pack_into("<I", e, 0x2C, 16)
            entries.append(bytes(e))
    # enough entries for the layout check
    filler = bytes([20] + [0] * (boards.ENTRY - 1))
    entries += [filler] * 1200
    rows = [bytes([r, 1]) + struct.pack("<H", 203) + bytes(6) + struct.pack("<H", 190) for r in (0, 1)]
    out = bytearray(struct.pack("<II", 910, len(entries)))
    out += b"".join(entries)
    out += struct.pack("<I", len(rows)) + b"".join(rows)
    out += struct.pack("<I", 0) + struct.pack("<I", 0)
    out += struct.pack("<I", len(pool)) + pool
    return bytes(out)


class DatabaseTest(unittest.TestCase):
    def test_append_keeps_every_entry_in_place(self):
        db = boards.Database.parse(make_db())
        before = list(db.entries)
        db.append_board(0, 910, "Mac Attack", "data/char/x.big|x_bord_s2x3_00.ssh")
        db.append_board(1, 911, "Ice Cold", "data/char/x.big|x_bord_s2x3_01.ssh")
        again = boards.Database.parse(db.build())
        rider0 = [e for e in again.entries if e[0] == 0]
        self.assertEqual(rider0[:4], [e for e in before if e[0] == 0])
        new = rider0[4]
        self.assertEqual(again.ident(new), 910)
        self.assertTrue(again.is_board(new))
        self.assertEqual(again.string(struct.unpack_from("<I", new, 0x14)[0]), "Mac Attack")
        self.assertEqual(again.texture(new), "data/char/x.big|x_bord_s2x3_00.ssh")
        self.assertEqual(again.ids, 912)
        self.assertEqual(len(again.rows), 4)
        # each rider's rows stay one run, in id order
        self.assertEqual([(r[0], struct.unpack_from("<H", r, 2)[0]) for r in again.rows],
                         [(0, 203), (0, 910), (1, 203), (1, 911)])
        # entries of other riders and the filler keep their order
        self.assertEqual([e for e in again.entries if e[0] == 20], [e for e in before if e[0] == 20])

    def test_template_is_a_bought_board(self):
        db = boards.Database.parse(make_db())
        self.assertEqual(db.ident(db.template(0)), 203)
        self.assertEqual(db.free_slots(0), boards.CARD_SLOTS - 4)

    def test_rejects_other_files(self):
        with self.assertRaises(boards.FormatError):
            boards.Database.parse(b"\0" * 64)


class ArchiveTest(unittest.TestCase):
    def test_add_and_rebuild(self):
        arch = boards.Archive([("a.ssh", b"A" * 3000), ("b.ssh", b"B" * 10)], b"L231")
        arch.add("new.ssh", b"N" * 5)
        again = boards.Archive.parse(arch.build())
        self.assertEqual(again.names(), ["a.ssh", "b.ssh", "new.ssh"])
        self.assertEqual(again.get("NEW.SSH"), b"N" * 5)
        self.assertEqual(again.get("a.ssh"), b"A" * 3000)
        self.assertEqual(again.trailer, b"L231")


def make_texture() -> bytes:
    """An SHPS like the game's board textures: swizzled, PSMT8 palette."""
    out = bytearray(b"SHPS" + bytes(4) + struct.pack("<I", 1) + b"G357" + b"bord" + struct.pack("<I", 32))
    out += bytes(32 - len(out))
    head = bytearray(16)
    head[0] = 2
    head[1:4] = (16 + 128 * 128).to_bytes(3, "little")
    struct.pack_into("<HH", head, 4, 128, 128)
    struct.pack_into("<I", head, 12, 0x2000)
    pixels = bytearray(128 * 128)
    for y in range(128):
        for x in range(128):
            pixels[boards.swizzle_index(x, y, 128)] = (x // 16 + 8 * (y // 16)) & 0xFF
    pal = bytearray(16)
    pal[0] = 0x21
    pal[1:4] = (16 + 1024).to_bytes(3, "little")
    struct.pack_into("<I", pal, 12, 0x2000)
    colours = bytearray(1024)
    for i in range(256):
        colours[4 * boards.clut_slot(i):4 * boards.clut_slot(i) + 4] = bytes((i, 255 - i, i // 2, 0x40))
    out += head + pixels + pal + colours
    struct.pack_into("<I", out, 4, len(out))
    return bytes(out)


class TextureTest(unittest.TestCase):
    def test_decode(self):
        tex = boards.Texture.parse(make_texture())
        # stored at half range: shown doubled
        self.assertEqual(tex.rgba[0], (0, 255, 0, 128))
        i = 9  # x 16..31, y 16..31
        self.assertEqual(tex.rgba[20 * 128 + 20], (2 * i, 255, 2 * (i // 2), 128))

    def test_swizzle_is_a_permutation(self):
        seen = {boards.swizzle_index(x, y, 128) for y in range(128) for x in range(128)}
        self.assertEqual(seen, set(range(128 * 128)))

    def test_median_cut_limits_colours(self):
        hist = {(i, i * 3 % 256, i * 7 % 256): 1 for i in range(256)}
        palette, assign = boards.median_cut(hist, 16)
        self.assertLessEqual(len(palette), 16)
        self.assertEqual(set(assign), set(hist))


class NameTest(unittest.TestCase):
    def test_names(self):
        self.assertEqual(boards.check_name(" Cut 'n' Scratch "), "Cut 'n' Scratch")
        for bad in ("", "x" * 21, "Snow ☃", "über"):
            with self.assertRaises(boards.FormatError):
                boards.check_name(bad)


if __name__ == "__main__":
    unittest.main()

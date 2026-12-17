"""Tests for the font reader and writer, on fonts made up here (no game data)."""

import unittest

import sfn


def glyph(code: int, width: int, height: int, value: int = 15, advance: int | None = None) -> sfn.Glyph:
    rows = [[value if (x + y) % 3 else 0 for x in range(width)] for y in range(height)]
    return sfn.Glyph(code, advance if advance is not None else width + 1, 1, 2, rows)


def font(codes: str, height: int, line: int = 20) -> sfn.Font:
    glyphs = {ord(ch): glyph(ord(ch), 6 + i % 5, height) for i, ch in enumerate(codes)}
    glyphs[ord("H")] = glyph(ord("H"), 9, height)
    return sfn.Font(line, glyphs, {(ord("H"), ord(codes[0])): -2})


class FontFile(unittest.TestCase):
    def test_a_written_font_reads_back_the_same(self):
        f = font("ABC abc123", 12)
        back = sfn.read(sfn.write(f))
        self.assertEqual(back.line, 20)
        self.assertEqual(back.glyphs, f.glyphs)
        self.assertEqual(back.kerning, f.kerning)

    def test_the_file_has_tricky_s_layout(self):
        data = sfn.write(font("AB", 10))
        self.assertEqual(data[:4], b"FNTS")
        self.assertEqual(int.from_bytes(data[8:10], "little"), 200)
        self.assertEqual(int.from_bytes(data[10:12], "little"), 3)  # A, B and the H
        self.assertEqual(int.from_bytes(data[0x14:0x18], "little"), 0x20)

    def test_what_is_not_a_font_is_refused(self):
        with self.assertRaises(sfn.FormatError):
            sfn.read(b"SHPS" + bytes(64))

    def test_a_far_taller_glyph_stands_beside_the_rows(self):
        f = font("ABCDEFGHIJKLMNOPQRSTUVWXYZ", 12)
        f.glyphs[0xA0] = glyph(0xA0, 40, 120)
        back = sfn.read(sfn.write(f))
        self.assertEqual(back.glyphs[0xA0], f.glyphs[0xA0])
        self.assertEqual(back.glyphs[ord("Q")], f.glyphs[ord("Q")])

    def test_glyphs_that_do_not_fit_are_refused(self):
        f = font("AB", 10)
        for code in range(0x100, 0x100 + 60):
            f.glyphs[code] = glyph(code, 120, 120)
        with self.assertRaises(sfn.FormatError):
            sfn.write(f)


class Merging(unittest.TestCase):
    def test_missing_glyphs_come_from_the_other_font_at_this_font_s_size(self):
        first, rest = font("AB", 16), font("AB?", 20)
        merged = sfn.merged(first, rest)
        self.assertEqual(merged.glyphs[ord("A")], first.glyphs[ord("A")])
        got = merged.glyphs[ord("?")]
        self.assertEqual(got.height, 16)
        self.assertEqual(got.advance, round(rest.glyphs[ord("?")].advance * 0.8))
        self.assertTrue(any(v for row in got.rows for v in row))
        self.assertTrue(all(0 <= v <= 15 for row in got.rows for v in row))

    def test_a_picture_among_the_glyphs_is_kept_as_it_is(self):
        first, rest = font("AB", 16), font("AB", 20)
        rest.glyphs[0xA0] = glyph(0xA0, 40, 120)
        self.assertEqual(sfn.merged(first, rest).glyphs[0xA0], rest.glyphs[0xA0])

    def test_kerning_of_replaced_letters_is_not_taken_over(self):
        first, rest = font("AB", 16), font("AB?", 20)
        rest.kerning = {(ord("A"), ord("B")): -5, (ord("?"), 0x3F): -5}
        merged = sfn.merged(first, rest)
        self.assertNotIn((ord("A"), ord("B")), merged.kerning)
        self.assertEqual(merged.kerning[(ord("?"), 0x3F)], -4)


class Lettering(unittest.TestCase):
    def test_a_line_is_cut_to_what_is_drawn(self):
        f = font("AB", 10)
        rows = sfn.text_rows(f, "AB")
        self.assertEqual(len(rows), 10)
        self.assertEqual(len(rows[0]), f.glyphs[ord("A")].advance + f.glyphs[ord("B")].width)

    def test_a_letter_the_font_lacks_is_an_error(self):
        with self.assertRaises(sfn.FormatError):
            sfn.text_rows(font("AB", 10), "A?")

    def test_lettering_fits_its_box_and_keeps_to_its_side(self):
        f = font("AB", 10)
        scale = sfn.fit(f, "AB", 60, 30, 2)
        for side in (-1, 0, 1):
            cover, around = sfn.lettering(f, "AB", 60, 30, 2, scale, side=side)
            self.assertEqual((len(cover), len(cover[0])), (30, 60))
            columns = [x for row in cover for x, v in enumerate(row) if v > 0]
            self.assertGreaterEqual(min(columns), 0)
            self.assertLess(max(columns), 60)
            # the rim is around the letters, never less than they are
            self.assertTrue(all(a >= c for ra, rc in zip(around, cover) for a, c in zip(ra, rc)))
            # The rim stays clear of the box's edge on every side: a rim on
            # the edge is cut off straight when the picture is enlarged.
            self.assertEqual(sum(around[0]) + sum(around[-1]) + sum(row[0] + row[-1] for row in around), 0)
        left = sfn.lettering(f, "A", 60, 30, 2, 1.0, side=-1)[0]
        right = sfn.lettering(f, "A", 60, 30, 2, 1.0, side=1)[0]
        first = lambda cover: min(x for row in cover for x, v in enumerate(row) if v > 0)  # noqa: E731
        self.assertLess(first(left), 8)
        self.assertGreater(first(right), 40)

    def test_scaling_keeps_a_flat_picture_flat(self):
        rows = sfn.scaled([[15] * 8 for _ in range(8)], 20, 5)
        self.assertEqual((len(rows), len(rows[0])), (5, 20))
        self.assertTrue(all(abs(v - 15) < 1e-6 for row in rows for v in row))


class Shadow(unittest.TestCase):
    def test_a_shadow_falls_down_and_right_only(self):
        cover, around = sfn.lettering(font("A", 8), "A", 24, 24, 2, 1.0, shadow=True)
        ys = [y for y in range(24) for x in range(24) if cover[y][x] > 0]
        xs = [x for y in range(24) for x in range(24) if cover[y][x] > 0]
        ays = [y for y in range(24) for x in range(24) if around[y][x] > 0]
        axs = [x for y in range(24) for x in range(24) if around[y][x] > 0]
        self.assertEqual((min(ays), min(axs)), (min(ys), min(xs)))
        self.assertEqual((max(ays), max(axs)), (max(ys) + 2, max(xs) + 2))


if __name__ == "__main__":
    unittest.main()

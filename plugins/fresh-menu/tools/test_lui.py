import struct
import unittest

import lui


def tagged(first, values):
    return b"".join(struct.pack("<HH", first + i, v) for i, v in enumerate(values))


def screen(*colour_lists):
    return b"\x80\x53\0\0" + b"\0" * 16 + b"".join(colour_lists) + b"\x01\x02\x03"


def lui_file(blobs):
    table = 24
    head = bytearray(b"IYF\0" + b"\0" * 8 + struct.pack("<III", table, 0, 0))
    body_at = table + 4 + 8 * len(blobs)
    entries, body = b"", b""
    for i, blob in enumerate(blobs):
        entries += struct.pack("<II", 0x100 + i, body_at + len(body) - table)
        body += blob
    tail = b"OBJECTS!" + b"THIRD..."
    struct.pack_into("<II", head, 16, body_at + len(body), body_at + len(body) + 8)
    return bytes(head) + struct.pack("<I", len(blobs)) + entries + body + tail


class RefPack(unittest.TestCase):
    def test_literals_round_trip(self):
        for size in (0, 1, 3, 4, 111, 112, 113, 1000):
            data = bytes(range(256)) * 4
            self.assertEqual(lui.refpack_decode(lui.refpack_encode(data[:size])), data[:size])

    def test_back_references_are_read(self):
        # "abcd", then 2-byte command: no literal, copy 4 from 4 back; end.
        packed = b"\x10\xfb\x00\x00\x08" + b"\xe0abcd" + bytes([0x04, 0x03]) + b"\xfc"
        self.assertEqual(lui.refpack_decode(packed), b"abcdabcd")

    def test_bad_data_is_an_error(self):
        with self.assertRaises(lui.FormatError):
            lui.refpack_decode(b"nope!")
        with self.assertRaises(lui.FormatError):
            lui.refpack_decode(b"\x10\xfb\x00\x00\x09\xe0abcd\xfc")


class Colours(unittest.TestCase):
    def test_colours_are_found_in_every_list_and_changed(self):
        s = screen(tagged(0x0D, [255, 155, 62, 0]), tagged(0x05, [7]), tagged(0x1A, [128, 53, 105, 140]),
                   b"\x99", tagged(0x23, [255, 53, 105, 140]))  # the last list at an odd offset: not a list
        self.assertEqual(lui.colours(s), {(155, 62, 0): 1, (53, 105, 140): 1})
        out = lui.recolour(s, lambda rgb: (1, 2, 3))
        self.assertEqual(lui.colours(out), {(1, 2, 3): 2})
        self.assertEqual(len(out), len(s))
        self.assertEqual(out[:20], s[:20])

    def test_other_ids_and_large_values_are_not_colours(self):
        self.assertEqual(lui.colours(screen(tagged(0x0E, [255, 1, 2, 3]))), {})
        self.assertEqual(lui.colours(screen(tagged(0x0D, [255, 300, 2, 3]))), {})

    def test_fresher_keeps_greys_and_text_and_lifts_colour(self):
        for same in ((255, 255, 255), (0, 0, 0), (192, 192, 192), (37, 7, 5)):
            self.assertEqual(lui.fresher(same), same)
        self.assertEqual(lui.fresher((155, 62, 0)), (238, 98, 0))
        # the stat bars' filled squares: the same orange, with the colours
        self.assertEqual(lui.fresher((188, 87, 9)), (238, 98, 0))
        self.assertEqual(lui.fresher((188, 87, 9), colours=False), (188, 87, 9))
        # a dark blue panel is lifted, dark text of another hue is not
        r, g, b = lui.fresher((4, 45, 74))
        self.assertTrue(b > 120 and b > g > r)
        self.assertEqual(lui.fresher((64, 0, 0)), (64, 0, 0))
        r, g, b = lui.fresher((53, 105, 140))
        self.assertTrue(b > 140 and r < 53 and b > g > r)  # still blue, stronger

    def test_each_part_changes_only_its_colours(self):
        brown, panel, blue = (155, 62, 0), (4, 45, 74), (53, 105, 140)
        only = lambda part: lui.change_for(lui.PARTS[part])  # noqa: E731
        self.assertEqual([only("selection")(c) != c for c in (brown, panel, blue)], [True, False, False])
        self.assertEqual([only("panels")(c) != c for c in (brown, panel, blue)], [False, True, False])
        self.assertEqual([only("colours")(c) != c for c in (brown, panel, blue)], [False, False, True])
        self.assertEqual(lui.change_for("cps")(blue), lui.fresher(blue))
        self.assertEqual(len(lui.variants()), 15)
        self.assertTrue({"c", "r", "cpsr", "ps"} <= set(lui.variants()))
        self.assertEqual(lui.change_for("r")(blue), blue)

    def test_rows_are_found_by_their_states(self):
        black, white = (0, 0, 0), (255, 255, 255)
        gap = b"\0" * 12
        row = lambda name: lambda rgb: record(name, rgb)  # noqa: E731
        a, b, c = row(1), row(2), row(3)
        # three rows, three states: the white moves; then a lone run that is not a list
        states = [a(white) + b(black) + c(black), a(black) + b(white) + c(black), a(black) + b(black) + c(white)]
        other = a(black) + b(white)
        tail = gap.join(states + [other])
        scr = laid_out({1: lui.TEXT, 2: lui.TEXT, 3: lui.TEXT}, tail)
        # the layout table's records are a state like the others: 3 + 9
        out = lui.recolour(scr, lambda rgb: rgb, rows=True)
        self.assertEqual(len(lui.row_places(scr)), 12)
        self.assertEqual(lui.colours(out), {white: 6 + 3 + 1, lui.SELECTED: 3, black: 1})
        self.assertEqual(lui.recolour(scr, lambda rgb: rgb), scr)
        # the white always at the same place: not a list
        self.assertEqual(lui.row_places(laid_out({1: lui.TEXT, 2: lui.TEXT, 3: lui.TEXT}, gap.join([states[0], states[0]]))), [])
        # pictures are not rows
        self.assertEqual(lui.row_places(laid_out({1: 17, 2: 17, 3: 17}, tail)), [])

    def test_white_text_is_made_white_on_screen_and_pictures_are_left(self):
        white, grey = (255, 255, 255), (192, 192, 192)
        scr = laid_out({1: lui.TEXT, 2: 17, 3: lui.TEXT}, record(1, white) + record(2, white) + record(3, grey), layout=white)
        self.assertEqual(len(lui.text_places(scr)), 2 + 2)  # two text widgets, in the layout table and in the states
        out = lui.recolour(scr, lambda rgb: rgb, white=True)
        full = (lui.FULL,) * 3
        self.assertEqual(lui.colours(out), {full: 2 + 1, white: 1 + 1, grey: 1})
        self.assertEqual(lui.recolour(scr, lambda rgb: rgb), scr)
        self.assertEqual(lui.text_places(b"\0" * 200), [])


class Tab(unittest.TestCase):
    def shape(self, name, corners):
        tags = [(0, 235), (1, 149), (0x15, corners[0][0]), (0x16, corners[0][1]), (0x1A, 255), (0x1E, corners[1][0]), (0x1F, corners[1][1])]
        body = b"".join(struct.pack("<Hh", *t) for t in tags)
        return struct.pack("<HHI", lui.LAYOUT_RECORD, 8 + len(body), name) + body

    def test_the_frames_tab_is_raised_and_other_shapes_are_left(self):
        tab = self.shape(lui.TAB, ((4, 25), (24, 3)))
        other = self.shape(0x1234, ((4, 25), (24, 3)))
        changed = self.shape(lui.TAB, ((4, 20), (24, 3)))  # not the game's tab: left
        scr = b"\0" * 20 + tab + other + changed
        out = lui.raised_tab(scr)
        self.assertEqual(out[20:20 + len(tab)], self.shape(lui.TAB, ((4, 25 - lui.TAB_RAISE), (24, 3 - lui.TAB_RAISE))))
        self.assertEqual(out[20 + len(tab):], other + changed)
        self.assertEqual(lui.recolour(scr, lambda rgb: rgb), scr)
        self.assertEqual(lui.recolour(scr, lambda rgb: rgb, tab=True), out)


def record(name: int, rgb, alpha: int = 255) -> bytes:
    """A layout record of a widget with a simple colour."""
    tags = [(t, 0) for t in (14, 0, 1, 3, 4, 5, 6, 7, 9, 10, 12)] + [(13 + i, v) for i, v in enumerate((alpha, *rgb))]
    out = struct.pack("<HHI", lui.LAYOUT_RECORD, lui.ROW_STEP, name) + b"".join(struct.pack("<HH", *t) for t in tags)
    assert len(out) == lui.ROW_STEP
    return out


def laid_out(widgets: dict[int, int], tail: bytes, layout=(0, 0, 0)) -> bytes:
    """A screen of `widgets` (name -> class), each with a layout record of
    the colour `layout`, and `tail` as its states."""
    table = b"".join(struct.pack("<HHI", cls, 8, name) for name, cls in widgets.items())
    records = b"".join(record(name, layout) for name in widgets)
    header = struct.pack("<IIIII", 0x1234, 0, 20 + len(table), 0, len(widgets))
    # the states do not follow the layout table directly
    return header + table + struct.pack("<8xIHH", 12 + len(records), 0, len(widgets)) + records + b"\0" * 12 + tail


class File(unittest.TestCase):
    def test_a_file_keeps_its_tables_when_screens_grow(self):
        coloured = screen(tagged(0x0D, [255, 53, 105, 140]) * 40)
        plain = screen(tagged(0x05, [7]) * 10)
        blobs = [lui.refpack_encode(plain), lui.refpack_encode(coloured) + b"\0" * 5, b"raw!"]
        data = lui_file(blobs)
        out, changed = lui.recoloured(data)
        self.assertEqual(changed, 1)
        self.assertTrue(out.endswith(b"OBJECTS!THIRD..."))
        objects, third = struct.unpack_from("<II", out, 16)
        self.assertEqual(out[objects:objects + 8], b"OBJECTS!")
        self.assertEqual(out[third:third + 8], b"THIRD...")
        listed = lui.screens(out)
        self.assertEqual([sid for sid, _, _ in listed], [0x100, 0x101, 0x102])
        self.assertEqual(lui.refpack_decode(out[listed[0][1]:listed[0][2]]), plain)
        got = lui.refpack_decode(out[listed[1][1]:listed[1][2]])
        self.assertEqual(lui.colours(got), {lui.fresher((53, 105, 140)): 40})
        self.assertEqual(out[listed[2][1]:listed[2][2]], b"raw!")
        self.assertEqual((listed[1][2] - listed[1][1] - len(blobs[1])) % 16, 0)

    def test_not_a_lui_file_is_an_error(self):
        with self.assertRaises(lui.FormatError):
            lui.screens(b"nothing of the kind, really")


if __name__ == "__main__":
    unittest.main()

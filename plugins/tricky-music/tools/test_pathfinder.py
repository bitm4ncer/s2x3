"""`python3 -m unittest discover -s tools` in the plugin folder. No disc needed:
the maps here are written by hand."""

import struct
import unittest

import pathfinder
from pathfinder import Map, Node


def map31(nodes, samples, events, routers, sections=2):
    """A Pathfinder 3.1 map: `nodes` as (sample, [(low, high, next)]), `events`
    as router numbers, `routers` as node numbers."""
    records = [struct.pack("<H", s) + bytes(9) + bytes([len(b)]) + b"".join(struct.pack("<BBH", *x) for x in b)
               for s, b in nodes]
    out = b"xDFP\x03\x01\xb0\x00" + bytes(4) + bytes([0, 1, sections, len(events), len(routers), 0])
    out += struct.pack("<H", len(records)) + bytes(16)
    body_at = len(out) + 2 * len(records)
    body_at += -body_at % 4
    offsets, body = b"", b""
    for record in records:
        offsets += struct.pack("<H", (body_at + len(body)) // 4)
        body += record
    out += offsets + bytes(body_at - len(out) - len(offsets)) + body
    matrix = b"".join(bytes([r]) * sections for r in events)
    out += matrix + bytes(-len(matrix) % 4)
    out += b"".join(struct.pack("<BBH", 0xFF, 1, n) for n in routers)
    table = len(out) + 4
    out += struct.pack("<II", table // 4, (table + 4) // 4)
    return out + b"".join(struct.pack("<II", o // 4, ms) for o, ms in samples)


SONG = map31(
    nodes=[(0, [(0, 39, 2), (39, 127, 3)]), (0xFFFF, [(0, 127, 0)]), (1, [(0, 127, 3)]), (2, [(0, 127, 1)])],
    samples=[(0, 1734), (0x10900, 1733)],
    events=[1, 0],
    routers=[0xFFFF, 0],
)


class Pathfinder(unittest.TestCase):
    def test_a_31_map_is_read(self):
        song = pathfinder.parse3(SONG)
        self.assertEqual(song.nodes[0], Node(0, [(0, 39, 2), (39, 127, 3)]))
        self.assertEqual(song.nodes[1].sample, 0xFFFF)
        self.assertEqual(song.samples, [(0, 1734), (0x10900, 1733)])
        self.assertEqual(song.event_nodes, [0, None])

    def test_the_converted_map_keeps_nodes_branches_and_samples(self):
        song = pathfinder.parse3(SONG)
        back = pathfinder.parse4(pathfinder.convert(SONG, events=46))
        self.assertEqual(back.nodes, song.nodes)
        self.assertEqual(back.samples, song.samples)
        self.assertEqual(back.event_nodes, [0] + [None] * 45)

    def test_the_converted_header_is_what_ssx3_checks(self):
        out = pathfinder.convert(SONG)
        self.assertEqual(out[:4], b"xDFP")
        self.assertEqual(out[4], 4)                      # PATH_AddMap refuses any other major version
        self.assertEqual(struct.unpack_from("<H", out, 0x12)[0], 4)
        first = struct.unpack_from("<H", out, 0x20)[0] * 4
        self.assertEqual(first, 0x28)                    # the node table sits at 0x20, padded to a word
        self.assertEqual((struct.unpack_from(">I", out, first + 4)[0] >> 20) & 0xF, 2)

    def test_the_song_starts_where_its_first_event_starts(self):
        song = map31([(0, [(0, 127, 1)]), (0, [(0, 127, 2)]), (1, [(0, 127, 2)])], [(0, 500)], [0], [1])
        self.assertEqual(pathfinder.parse4(pathfinder.convert(song)).event_nodes[0], 1)

    def test_a_sample_off_the_0x80_grid_is_refused(self):
        song = Map([Node(1, [])], [(0x44, 100)], 2, [])
        with self.assertRaises(pathfinder.FormatError):
            pathfinder.build4(song, 4)

    def test_other_versions_are_refused(self):
        with self.assertRaises(pathfinder.FormatError):
            pathfinder.parse3(pathfinder.convert(SONG))
        with self.assertRaises(pathfinder.FormatError):
            pathfinder.parse4(SONG)

    def test_a_branch_out_of_the_table_is_refused(self):
        with self.assertRaises(pathfinder.FormatError):
            pathfinder.parse3(map31([(1, [(0, 127, 9)])], [(0, 100)], [0], [0]))


if __name__ == "__main__":
    unittest.main()

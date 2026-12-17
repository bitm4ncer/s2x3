import io
import struct
import unittest

import disc
import songs

TRICKY = """
# comment
[GLOBAL]
    BASEPATH = "|data\\audio\\"
[System Overload]
     PATHDATA = "systemover.mpf"
     MUSDATA = "systemover.mus"
     LOOPDATA = "sysloopz.bnk"
     BPM = 138.6
     DELAYCOUNT = 4
     EIGHTH
     PATHLEVEL = 85
[Slayboarder]
     PATHDATA = "slayboarder.mpf"
[SlayBreak]
     PATHDATA = "slaybreak.mpf"
[Menu]
     PATHDATA = "ssxmenu.mpf"
"""


class Songs(unittest.TestCase):
    def test_sections_and_switches(self):
        parsed = songs.parse(TRICKY)
        self.assertEqual([s.name for s in parsed], ["GLOBAL", "System Overload", "Slayboarder", "SlayBreak", "Menu"])
        self.assertEqual(parsed[1].stem, "systemover")
        self.assertIn(("EIGHTH", None), parsed[1].fields)

    def test_an_entry_keeps_tempo_and_drops_the_loop_bank(self):
        text = songs.entry(songs.parse(TRICKY)[1], "tr_")
        self.assertIn("[tr_systemo]", text)               # 10 characters: what the player keeps
        self.assertIn('MUSDATA = "tr_systemover.mus"', text)
        self.assertIn("BPM = 138.6", text)
        self.assertIn("    EIGHTH\r\n", text)
        self.assertIn("ADDTOFE = 1", text)
        self.assertIn('ARTIST = "DJ Huda Hudia"', text)
        self.assertIn('ALBUM = "SSX Tricky"', text)
        # a song nobody is named for carries the album as its artist
        self.assertIn('ARTIST = "SSX Tricky"', songs.entry(songs.parse(TRICKY)[4], "tr_"))
        self.assertNotIn("LOOPDATA", text)

    def test_course_prefixes_name_songs(self):
        parsed = songs.parse(TRICKY)[1:]
        courses = songs.course_songs('[PIPE]\n SONG = "Slayboarder"\n SONG = "Sys"\n[TRICK]\n SONG = "SlayBreak"\n')
        self.assertEqual(courses, {"PIPE": ["Slayboarder", "Sys"], "TRICK": ["SlayBreak"]})
        self.assertEqual(songs.resolve("Sys", parsed), 0)
        self.assertEqual(songs.resolve("Slayboarder", parsed), 1)
        self.assertEqual(songs.resolve("SlayBreak", parsed), 2)
        self.assertIsNone(songs.resolve("Nope", parsed))


def big(members, header_pad=0):
    table = b"".join(struct.pack(">II", 0, 0) + n.encode() + b"\0" for n, _ in members)
    header_size = 16 + len(table) + 8 + header_pad
    data, entries, pos = b"", b"", header_size
    for name, blob in members:
        entries += struct.pack(">II", pos, len(blob)) + name.encode() + b"\0"
        data += blob
        pos += len(blob)
    body = b"BIGF" + struct.pack("<I", pos) + struct.pack(">II", len(members), 16 + len(entries) + 8)
    return body + entries + b"L222\0\0\0\0" + data


class Archive(unittest.TestCase):
    def test_added_members_and_moved_originals_read_back(self):
        original = big([("data\\audio\\a.mpf", b"AAAA" * 64), ("data\\audio\\b.mus", b"B" * 5000)])
        src = io.BytesIO(b"\0" * 64 + original)
        archive = disc.Big(src, 64, len(original))
        out = io.BytesIO()
        other = io.BytesIO(b"xxSONGDATAxx")
        disc.extend_big(src, archive, out, [("data\\audio\\tr_x.mpf", b"MAP!"),
                                           ("data\\audio\\tr_x.mus", (other, 2, 8))], align=0x80)
        result = disc.Big(out, 0, len(out.getvalue()))
        self.assertEqual([n for n, _, _ in result.members],
                         ["data\\audio\\a.mpf", "data\\audio\\b.mus", "data\\audio\\tr_x.mpf", "data\\audio\\tr_x.mus"])
        for name, want in (("a.mpf", b"AAAA" * 64), ("b.mus", b"B" * 5000), ("tr_x.mpf", b"MAP!"), ("tr_x.mus", b"SONGDATA")):
            offset, size = result.find(name)
            self.assertEqual(out.getvalue()[offset:offset + size], want, name)
        self.assertEqual(struct.unpack_from("<I", out.getvalue(), 4)[0], len(out.getvalue()))
        self.assertEqual(result.trailer, b"L222\0\0\0\0")
        # a.mpf sat where the longer index now is: it moved; b.mus stayed
        self.assertNotEqual(result.find("a.mpf")[0], archive.find("a.mpf")[0] - 64)
        self.assertEqual(result.find("b.mus")[0], archive.find("b.mus")[0] - 64)


if __name__ == "__main__":
    unittest.main()

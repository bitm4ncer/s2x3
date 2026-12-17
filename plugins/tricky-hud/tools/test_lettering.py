"""The lettering the importer writes stays inside what the game draws of it."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "prepare"))

import prepare  # noqa: E402


class Lettering(unittest.TestCase):
    def test_every_lettering_lies_inside_the_games_cut_out(self):
        for picture, box, text, _fill, _rim, _group in prepare.LETTERING:
            cut = prepare.CUT_OUTS.get((picture, text))
            if cut is None:
                continue
            x0, y0, x1, y1 = prepare.DRAWN.get(text, box)
            u0, v0, u1, v1 = cut
            with self.subTest(text=text):
                self.assertTrue(
                    u0 <= x0 and v0 <= y0 and x1 <= u1 and y1 <= v1,
                    f"{text}: writes {(x0, y0, x1, y1)}, the game draws {cut}",
                )

    def test_the_hude_letterings_have_their_cut_outs(self):
        for picture, _box, text, *_ in prepare.LETTERING:
            if picture == "hude":
                self.assertIn((picture, text), prepare.CUT_OUTS)


if __name__ == "__main__":
    unittest.main()

"""Tests for the importer's preview-only run (no game data)."""
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "prepare"))
import prepare  # noqa: E402


class PreviewTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.out = Path(self.tmp.name)
        (self.out / "overlay").mkdir()
        (self.out / "overlay" / "x").write_text("applied board")
        (self.out / "boards.txt").write_text("first=910\n")
        (self.out / "applied.json").write_text('{"designs": []}')
        (self.out / "ready").write_text("")
        (self.out / "preview").mkdir()
        (self.out / "preview" / "old.json").write_text("old")
        self.real = prepare.write_preview

    def tearDown(self):
        prepare.write_preview = self.real
        self.tmp.cleanup()

    def applied(self):
        return {p: (self.out / p).read_bytes() for p in ("overlay/x", "boards.txt", "applied.json", "ready")}

    def test_preview_keeps_applied_boards(self):
        before = self.applied()

        def fake(iso, db, folder):
            (folder / "models.json").write_text('{"shapes": []}')
            return {}, None

        prepare.write_preview = fake
        prepare.prepare_preview(Path("disc.iso"), self.out, db=object())
        self.assertEqual(self.applied(), before)
        self.assertTrue((self.out / "preview" / "models.json").is_file())
        self.assertFalse((self.out / "preview" / "old.json").exists())
        self.assertFalse((self.out / "preview-staging").exists())

    def test_failed_preview_keeps_old_preview(self):
        def broken(iso, db, folder):
            (folder / "half.json").write_text("{")
            raise prepare.PrepareError("the disc could not be read")

        prepare.write_preview = broken
        with self.assertRaises(prepare.PrepareError):
            prepare.prepare_preview(Path("disc.iso"), self.out, db=object())
        self.assertEqual((self.out / "preview" / "old.json").read_text(), "old")
        self.assertFalse((self.out / "preview-staging").exists())



class ApplyTest(unittest.TestCase):
    """The full run with no designs: the preview is staged once and swapped in."""

    def test_apply_with_no_designs_swaps_in(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            saved = (prepare.write_preview, prepare.disc.read_file, prepare.boards.Database.parse)

            class Db:
                ids = 910

            def fake(iso, db, folder):
                (folder / "models.json").write_text('{"shapes": []}')
                return {}, None

            try:
                prepare.write_preview = fake
                prepare.disc.read_file = lambda *a, **k: b""
                prepare.boards.Database.parse = staticmethod(lambda data: Db())
                prepare.prepare(Path("disc.iso"), out, None)
            finally:
                prepare.write_preview, prepare.disc.read_file = saved[0], saved[1]
                prepare.boards.Database.parse = saved[2]
            self.assertTrue((out / "preview" / "models.json").is_file())
            self.assertTrue((out / "ready").exists())
            self.assertFalse((out / "staging").exists())


if __name__ == "__main__":
    unittest.main()

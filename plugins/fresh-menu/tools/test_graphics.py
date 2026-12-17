import unittest

try:
    import numpy as np
    from PIL import Image
    import graphics
except ImportError:  # Pillow and numpy are optional: only the pictures need them
    np = None


@unittest.skipIf(np is None, "needs Pillow and numpy")
class Graphics(unittest.TestCase):
    def test_a_redraw_is_larger_and_keeps_flat_colours(self):
        im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
        im.paste((255, 120, 0, 255), (4, 4, 12, 12))
        big = graphics.redraw(im, 4, 8)
        self.assertEqual(big.size, (64, 64))
        self.assertEqual(big.getpixel((32, 32)), (255, 120, 0, 255))
        self.assertEqual(big.getpixel((2, 2))[3], 0)

    def test_the_logo_room_is_the_first_run_of_rows(self):
        alpha = np.zeros((32, 32), dtype=np.uint8)
        alpha[2:8, 3:20] = 255   # the logo
        alpha[14:30, 0:32] = 255  # the next picture
        self.assertEqual(graphics.logo_room(alpha), ((3, 2, 20, 8), 14))

    def test_a_logos_body_is_found_without_its_spatter(self):
        alpha = np.zeros((40, 100), dtype=np.uint8)
        alpha[10:30, 20:80] = 255  # the body
        alpha[2, 5] = alpha[37, 95] = alpha[20, 90] = 255  # spatter
        self.assertEqual(graphics.main_shape(alpha), (20, 10, 80, 30))

    def test_the_logo_is_set_where_the_old_one_stood_and_not_into_the_next_picture(self):
        old = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
        old.paste((255, 255, 255, 200), (4, 2, 20, 10))
        old.paste((255, 120, 0, 255), (0, 16, 32, 32))
        logo = Image.new("RGBA", (64, 200), (0, 0, 0, 0))
        logo.paste((255, 255, 255, 255), (0, 0, 64, 200))  # far taller than the room
        out = graphics.with_logo(old.resize((128, 128), Image.NEAREST), old, logo, 4)
        self.assertEqual(out.getpixel((48, 24)), (255, 255, 255, 255))
        self.assertEqual(out.getpixel((48, 100)), (255, 120, 0, 255))

    def test_a_silhouettes_drawing_takes_its_place_and_the_rest_is_enlarged(self):
        import tempfile
        from pathlib import Path

        old = Image.new("RGBA", (16, 16), (10, 20, 30, 255))
        with tempfile.TemporaryDirectory() as tmp:
            picture = Path(tmp) / "drawing.png"
            Image.new("RGBA", (40, 10), (255, 255, 255, 255)).save(picture)
            out = graphics.with_silhouettes(old, picture, (0, 12, 16, 16), 4)
        self.assertEqual(out.size, (64, 64))
        self.assertEqual(out.getpixel((30, 20)), (10, 20, 30, 255))
        self.assertEqual(out.getpixel((30, 56)), (255, 255, 255, 255))

    def test_a_mountain_drawing_gives_the_colours_and_the_disc_how_see_through(self):
        import tempfile
        from pathlib import Path

        old = Image.new("RGBA", (8, 8), (0, 0, 200, 100))
        with tempfile.TemporaryDirectory() as tmp:
            picture = Path(tmp) / "drawing.png"
            drawn = Image.new("RGBA", (8, 8), (0, 0, 0, 0))
            drawn.paste((10, 200, 10, 255), (0, 0, 4, 8))
            drawn.save(picture)
            out = graphics.with_mountain(old, picture, 4)
        self.assertEqual(out.getpixel((4, 16)), (10, 200, 10, 100))
        rest = out.getpixel((28, 16))  # enlarged: a rounding step off at most
        self.assertEqual((rest[0], rest[1], rest[3]), (0, 0, 100))
        self.assertAlmostEqual(rest[2], 200, delta=3)


if __name__ == "__main__":
    unittest.main()

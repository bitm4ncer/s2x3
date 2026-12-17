#!/usr/bin/env python3
"""Put SSX Tricky's boost meter (disc, ball, pole) and its TRICKY letters,
unlit and lit, into SSX 3's HUD texture, from the user's two discs.

Run by `ssx3 plugins prepare tricky-hud`: `SSX3_PLUGIN_DISC` is the SSX
Tricky image, `SSX3_BASE_DISC` the SSX 3 image, `SSX3_PLUGIN_OUT` where to
write. Everything written is derived from those discs and stays in the cache.

The plugin has three parts that are chosen on their own
(`SSX3_TRICKY_HUD_PARTS`): the meter, the layout (place, speed, time) and
the font. The texture is written once for each choice of meter and font
that changes it, and the plugin's code serves the one that is chosen; the
layout is code alone.

Written under `files/` (served by the plugin's code) and `overlay/`:

- `files/OV_1.<m|f|mf>.SSH`: SSX 3's in-game textures, with the meter's
  pictures (`m`), the lettering in Tricky's font (`f`) or both. In the picture `hude`, the
  place of the spring meter (which the plugin's code no longer draws) holds
  the Tricky pictures, in the colours of that picture's own palette. The
  lettering SSX 3 keeps as pictures (the place's digits and endings, "GO!",
  "FINISH!", "STYLE BONUS" and so on, in `hud` and `hude`) is written again
  in Tricky's font.
- `files/HUDFONT.SFN`, `files/FEFONT.SFN`: SSX Tricky's
  `TITLE.SFN` in place of SSX 3's HUD and menu fonts, with the characters
  Tricky's font lacks taken from the font it replaces.
- `overlay/DATA/UI/TRHUD.MAP`: where each picture is (`<name> <x> <y> <w> <h>`), for
  the plugin's code.
"""

from __future__ import annotations

import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tools"))

import disc  # noqa: E402
import sfn  # noqa: E402
import shps  # noqa: E402

#: The spring meter's pictures in `hude` (spring, rods): free once it is not drawn.
SPACE = (0, 0, 96, 156)
#: The spring meter's ball in `hude`, not drawn either: room for one letter.
BALL_SPACE = (146, 50, 178, 82)
#: The picture that goes there.
IN_BALL_SPACE = "ly"
#: Rough boxes in Tricky's `map4`; each picture is cut to what is drawn in it.
#: Only the silver ones are taken: the code colours them, which also keeps
#: them inside the greys of SSX 3's palette.
PICTURES = [
    ("disc", (0, 244, 50, 256)),
    ("ball", (198, 220, 238, 256)),
    ("pole", (243, 216, 248, 252)),
    ("t", (50, 227, 84, 254)),
    ("r", (86, 227, 109, 254)),
    ("i", (110, 222, 130, 254)),
    ("c", (88, 202, 108, 226)),
    ("k", (131, 218, 161, 254)),
    ("y", (164, 220, 196, 254)),
]
#: The lit letters are pictures of their own in Tricky's `map1`: bolder, with
#: a white cap and a shadow, and standing differently (the T lies). They are
#: red there; here they turn grey, so that the code can colour them yellow,
#: orange or red.
LIT = [
    ("lk", (134, 172, 162, 210)),
    ("li", (224, 184, 246, 218)),
    ("lt", (0, 185, 36, 212)),
    ("lr", (38, 185, 60, 212)),
    ("lc", (70, 186, 92, 210)),
    ("ly", (222, 222, 256, 254)),
    # The right end of the pill behind a trick's points: light grey with a
    # dark rim, to be coloured yellow. Left of it the pill is one column wide.
    ("pill", (224, 122, 245, 180)),
]
#: The meter's place holds a narrow column on the right (the pill's end and
#: the narrow letters under it) and rows of the other pictures left of it.
COLUMN = ["pill", "i", "li"]
ROWS = ["ball", "t", "k", "lk", "r", "y", "lt", "lr", "lc", "c", "pole", "disc"]
COLUMN_WIDTH = 21
#: SSX 3's fonts that become Tricky's: the HUD's and the menus'.
FONTS = ["HUDFONT.SFN", "FEFONT.SFN"]


def grey(colour: tuple[int, int, int, int]) -> tuple[int, int, int, int]:
    """A red letter's pixel as a grey the code can colour: the red body a
    middle grey, the white cap white, the shadow dark."""
    r, g, b, a = colour
    v = (r * 11 + max(g, b) * 9) // 20
    return (v, v, v, a)


def pack(sizes: list[tuple[str, int, int]], space: tuple[int, int, int, int]) -> dict[str, tuple[int, int]]:
    """Rows of pictures, one clear pixel between them."""
    x0, y0, x1, y1 = space
    x, y, row, placed = x0, y0, 0, {}
    for name, w, h in sizes:
        if x + w > x1:
            x, y, row = x0, y + row + 1, 0
        if x + w > x1 or y + h > y1:
            raise shps.FormatError(f"picture {name} ({w}x{h}) does not fit the meter's place")
        placed[name] = (x, y)
        x, row = x + w + 1, max(row, h)
    return placed


WHITE, DARK = (255, 255, 255), (38, 38, 38)
#: SSX 3 keeps some of its HUD's lettering as pictures. Each is written again
#: in Tricky's font, in its old place: (picture, box, text, letters, rim,
#: group). A colour of None is taken from the old picture. The place's
#: digits and endings stay white with a dark rim: the plugin's code colours
#: them. Letterings of one group are written at one size.
LETTERING = [
    ("hud", (0, 0, 133, 28), "FINISH!", None, None, None),
    ("hud", (0, 30, 212, 55), "CHECKPOINT", None, None, None),
    ("hud", (0, 55, 199, 81), "TIME BONUS", None, None, None),
    # The place: each box is the part of the picture the game draws.
    ("hud", (1, 85, 26, 125), "1", WHITE, DARK, "place"),
    ("hud", (31, 85, 73, 125), "2", WHITE, DARK, "place"),
    ("hud", (78, 85, 121, 125), "3", WHITE, DARK, "place"),
    ("hud", (125, 85, 168, 125), "4", WHITE, DARK, "place"),
    ("hud", (176, 85, 219, 125), "5", WHITE, DARK, "place"),
    ("hud", (212, 176, 254, 216), "6", WHITE, DARK, "place"),
    ("hud", (229, 86, 251, 125), "/", WHITE, DARK, None),
    ("hud", (217, 40, 255, 60), "rd", WHITE, DARK, "ending"),
    ("hud", (217, 63, 255, 83), "st", WHITE, DARK, "ending"),
    ("hud", (217, 130, 255, 150), "nd", WHITE, DARK, "ending"),
    ("hud", (217, 153, 255, 173), "th", WHITE, DARK, "ending"),
    ("hud", (0, 128, 172, 153), "TIME'S UP", None, None, None),
    ("hud", (0, 153, 208, 178), "KNOCKDOWN", None, None, None),
    ("hud", (54, 205, 136, 238), "BIG", (224, 16, 16), WHITE, None),
    ("hud", (52, 238, 152, 256), "CHALLENGE", (0, 0, 0), WHITE, None),
    ("hude", (136, 0, 256, 47), "GO!", None, None, None),
    ("hude", (60, 158, 124, 175), "STYLE", WHITE, DARK, "style"),
    ("hude", (60, 175, 124, 192), "BONUS", WHITE, DARK, "style"),
    ("hude", (156, 166, 232, 191), "OFF", None, None, "limits"),
    ("hude", (140, 191, 248, 213), "LIMITS", None, None, "limits"),
    ("hude", (108, 213, 256, 235), "MONSTER", None, None, "monster"),
    ("hude", (136, 235, 232, 256), "TRICK", None, None, "monster"),
]
#: Tricky's digits are wider than the places SSX 3 has for its own: the
#: place's digits are written a little narrower, to stand as tall.
SQUEEZE = {"place": 0.85}
#: Where in its box a lettering stands when it is not in the middle (-1
#: left, 1 right): the place's digit, its ending and the "/" close together.
SIDE = {"1": 1, "2": 1, "3": 1, "4": 1, "5": 1, "/": 1, "rd": -1, "st": -1, "nd": -1, "th": -1}
#: What an old lettering leaves outside its box: cleared as well.
OLD_RIMS = [
    ("hud", (46, 237, 52, 252)), ("hud", (51, 205, 54, 238)), ("hud", (136, 205, 152, 238)),
    ("hud", (0, 81, 256, 128)), ("hud", (212, 36, 256, 57)), ("hud", (215, 57, 256, 85)),
    ("hud", (212, 128, 256, 175)), ("hud", (209, 175, 256, 218)),
]
RIM = 2
#: Groups written with a shadow down and to the right and no line around
#: them: they stand beside text of the font ("+900"), which has that shadow.
SHADOWED = {"style"}
#: Pictures that go and get nothing in their place: SSX 3's "S", shown
#: below the meter while the rider stands switch. Tricky's HUD has none.
GONE = [("hude", (72, 210, 100, 240))]


def old_colours(image: shps.Image, box: tuple[int, int, int, int]) -> tuple[tuple[int, int, int], tuple[int, int, int]]:
    """The colours of an old lettering: of its common solid colours, the
    strongest is the letters' and the darkest the rim's."""
    counts: dict[tuple[int, int, int], int] = {}
    for y in range(box[1], box[3]):
        for x in range(box[0], box[2]):
            r, g, b, a = image.rgba(x, y)
            if a > 200:
                counts[(r, g, b)] = counts.get((r, g, b), 0) + 1
    if not counts:
        raise shps.FormatError(f"nothing drawn in {box}")
    common = [c for c in counts if counts[c] * 12 >= sum(counts.values())] or list(counts)
    fill = max(common, key=lambda c: (max(c), sum(c)))
    rim = min(common, key=sum)
    if sum(rim) > sum(fill) * 0.7:
        rim = tuple(v * 3 // 10 for v in fill)
    return fill, rim


#: What the game draws of a lettering, where that is less than the old
#: lettering's box: the whole texels inside the cut-out in the game's HUD
#: table (read from memory at 0x182c1c0.., `v0 u0 u1 v1` at +0xc; "TIME'S
#: UP" is 127.5 1.5 170.5 150.5). A lettering that reaches past it is cut
#: off in a straight line.
DRAWN = {
    "FINISH!": (2, 2, 132, 25),
    "CHECKPOINT": (2, 31, 211, 53),
    "TIME BONUS": (1, 57, 197, 80),
    "TIME'S UP": (2, 128, 170, 150),
    "KNOCKDOWN": (2, 153, 206, 176),
    # In `hude` two lines share one cut-out (`CUT_OUTS`): each line gets its
    # half of it, so nothing is written where the game does not draw.
    "GO!": (138, 2, 253, 44),
    "STYLE": (63, 162, 122, 175),
    "BONUS": (63, 175, 122, 189),
    "OFF": (149, 171, 240, 190),
    "LIMITS": (149, 190, 240, 210),
    "MONSTER": (114, 215, 252, 235),
    "TRICK": (114, 235, 252, 254),
}
#: The game's cut-outs of the `hude` letterings, as whole texels (`x1`, `y1`
#: exclusive like the boxes above). Read from the HUD table in a RAM dump of
#: a race (texture 0x641; `v0 u0 u1 v1` at +0xc, as fractions of 256): "OFF
#: LIMITS" is 170.5 148.5 240.5 210.5. Writing past it cut "LIMITS" off at
#: both ends.
CUT_OUTS = {
    ("hude", "GO!"): (138, 2, 253, 44),
    ("hude", "STYLE"): (63, 162, 122, 189),
    ("hude", "BONUS"): (63, 162, 122, 189),
    ("hude", "OFF"): (149, 171, 240, 210),
    ("hude", "LIMITS"): (149, 171, 240, 210),
    ("hude", "MONSTER"): (114, 215, 252, 254),
    ("hude", "TRICK"): (114, 215, 252, 254),
}


def write_lettering(images: dict[str, shps.Image], font: sfn.Font) -> int:
    plans, scales, old = [], {}, []
    for picture, box, text, fill, rim, group in LETTERING:
        image = images[picture]
        if fill is None:
            fill, rim = old_colours(image, box)
        old.append((image, box))
        box = DRAWN.get(text, box)
        squeeze = SQUEEZE.get(group, 1.0)
        scale = sfn.fit(font, text, box[2] - box[0], box[3] - box[1], RIM, squeeze)
        if group is not None:
            scales[group] = min(scale, scales.get(group, scale))
        plans.append((image, box, text, fill, rim, group, scale, squeeze))
    # All old letterings go before a new one is written: their rims overlap.
    for image, (x0, y0, x1, y1) in old:
        clear = image.nearest((0, 0, 0, 0))
        for y in range(y0, y1):
            for x in range(x0, x1):
                image.put(x, y, clear)
    # The old lettering's rim reaches past its box, into the cut-out: the
    # whole cut-out is cleared, it shows nothing but the new lettering.
    for picture, (x0, y0, x1, y1) in OLD_RIMS + sorted({(p, c) for (p, _t), c in CUT_OUTS.items()}):
        image = images[picture]
        clear = image.nearest((0, 0, 0, 0))
        for y in range(y0, y1):
            for x in range(x0, x1):
                image.put(x, y, clear)
    chosen: dict[tuple[int, tuple[int, int, int, int]], int] = {}
    for image, (x0, y0, x1, y1), text, fill, rim, group, scale, squeeze in plans:
        scale = scales.get(group, scale)
        cover, around = sfn.lettering(
            font, text, x1 - x0, y1 - y0, RIM, scale, squeeze, SIDE.get(text, 0), group in SHADOWED)
        for y in range(y1 - y0):
            for x in range(x1 - x0):
                # 16 steps are plenty for 256 colours, and keep this quick.
                c, r = round(cover[y][x] * 15) / 15, round(around[y][x] * 15) / 15
                if r == 0:
                    continue
                colour = tuple(round(fill[i] * c + rim[i] * (1 - c)) for i in range(3)) + (round(255 * max(c, r)),)
                key = (id(image), colour)
                if key not in chosen:
                    chosen[key] = image.nearest(colour)
                image.put(x0 + x, y0 + y, chosen[key])
    return len(plans)


#: The texture's variants: the parts that change it (`m` the meter's
#: pictures, `f` the lettering), by the letters of `SSX3_TRICKY_HUD_PARTS`.
VARIANTS = ["m", "f", "mf"]


def place_pictures(target_file: bytearray, tricky: dict[str, shps.Image]) -> list[str]:
    """Tricky's meter pictures into `hude` of `target_file`, over the spring
    meter's; SSX 3's "S" below the meter goes. Returns the map's lines."""
    source, lit = tricky["map4"], tricky["map1"]
    images = shps.images(target_file, swapped=True)
    target = images["hude"]

    cut = [(name, source, shps.bounds(source, box)) for name, box in PICTURES]
    cut += [(name, lit, shps.bounds(lit, box)) for name, box in LIT]
    sizes = [(name, b[2] - b[0], b[3] - b[1]) for name, _, b in cut]
    by_name = {size[0]: size for size in sizes}
    x0, y0, x1, y1 = SPACE
    placed = pack([by_name[name] for name in ROWS], (x0, y0, x1 - COLUMN_WIDTH - 1, y1))
    x, y = x1 - COLUMN_WIDTH, y0
    for name in COLUMN:
        _, w, h = by_name[name]
        if w > COLUMN_WIDTH or y + h > y1:
            raise shps.FormatError(f"picture {name} ({w}x{h}) does not fit the meter's place")
        placed[name] = (x, y)
        y += h + 1
    placed.update(pack([by_name[IN_BALL_SPACE]], BALL_SPACE))
    if len(placed) != len(sizes):
        raise shps.FormatError("a picture has no place in the HUD texture")

    clear = target.nearest((0, 0, 0, 0))
    for x0, y0, x1, y1 in (SPACE, BALL_SPACE):
        for y in range(y0, y1):
            for x in range(x0, x1):
                target.put(x, y, clear)
    chosen: dict[tuple[int, int, int, int], int] = {}
    lines = []
    for name, picture, (bx0, by0, bx1, by1) in cut:
        px, py = placed[name]
        for y in range(by0, by1):
            for x in range(bx0, bx1):
                colour = picture.rgba(x, y)
                if picture is lit:
                    colour = grey(colour)
                if colour not in chosen:
                    chosen[colour] = target.nearest(colour)
                target.put(px + x - bx0, py + y - by0, chosen[colour])
        lines.append(f"{name} {px} {py} {bx1 - bx0} {by1 - by0}")
    for picture, (x0, y0, x1, y1) in GONE:
        image = images[picture]
        gone = image.nearest((0, 0, 0, 0))
        for y in range(y0, y1):
            for x in range(x0, x1):
                image.put(x, y, gone)
    return [f"atlas {target.width} {target.height}"] + lines


def prepare(tricky_iso: Path, ssx3_iso: Path, out: Path) -> None:
    overlay, files = out / "overlay", out / "files"
    ready = out / "ready"
    ready.unlink(missing_ok=True)

    tricky = shps.images(bytearray(disc.read_file(tricky_iso, "DATA/TEXTURES/HUDGAME.SSH")), swapped=False)
    original = disc.read_file(ssx3_iso, "DATA/UI/OV_1.SSH")
    files.mkdir(parents=True, exist_ok=True)

    # Tricky's title font is the one its HUD writes in. It takes the place
    # of SSX 3's HUD font and of its menu font; the characters it lacks
    # (it has no "?", no accents) come from the font it replaces.
    title = sfn.read(disc.read_file(tricky_iso, "DATA/FONTS/TITLE.SFN"))
    for name in FONTS:
        old = sfn.read(disc.read_file(ssx3_iso, f"DATA/FONTS/{name}"))
        (files / name).write_bytes(sfn.write(sfn.merged(title, old)))

    lines, written = [], 0
    for variant in VARIANTS:
        target_file = bytearray(original)
        if "m" in variant:
            lines = place_pictures(target_file, tricky)
        if "f" in variant:
            written = write_lettering(shps.images(target_file, swapped=True), title)
        (files / f"OV_1.{variant}.SSH").write_bytes(target_file)

    # What an older importer left in the overlay would be served always.
    (overlay / "DATA/UI").mkdir(parents=True, exist_ok=True)
    (overlay / "DATA/UI/OV_1.SSH").unlink(missing_ok=True)
    for name in FONTS:
        (overlay / "DATA/FONTS" / name).unlink(missing_ok=True)
    (overlay / "DATA/UI/TRHUD.MAP").write_text("\n".join(lines) + "\n")
    ready.write_text("")
    print(f"[tricky-hud] {len(lines) - 1} pictures in the HUD texture, {written} letterings and {len(FONTS)} fonts in Tricky's font")


def main() -> int:
    try:
        prepare(Path(os.environ["SSX3_PLUGIN_DISC"]), Path(os.environ["SSX3_BASE_DISC"]),
                Path(os.environ["SSX3_PLUGIN_OUT"]))
    except KeyError as missing:
        print(f"[tricky-hud] {missing} is not set: run `ssx3 plugins prepare tricky-hud`", file=sys.stderr)
        return 2
    except (disc.FormatError, shps.FormatError, sfn.FormatError, OSError) as error:
        print(f"[tricky-hud] {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

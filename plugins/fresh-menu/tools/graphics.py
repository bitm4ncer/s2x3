"""Sharper menu pictures, as a texture pack for the launcher.

    graphics.py --dump <dir> --out <pack dir> [--logo <png>]
                [--silhouettes <svg or png>] [--mountain <svg or png>]

The menus' pictures are 256 pixels wide and are stretched over the whole
screen. The engine takes a larger picture in a texture's place when a file
named after the texture stands in its replacement folder (the name is the
engine's hash of what the texture decodes to; `SSX3_TEX_DUMP` and
`ssx3 dump-textures` write every texture under that name).

This reads the menu textures from such a dump and writes each `SCALE` times
larger, redrawn: every colour's area is enlarged on its own, as a shape with
a smooth outline, in place of enlarged squares. That suits flat pictures
(the big 3, the mountain, arrows and icons) and nothing else; photographs
come out blotchy and are left alone.

The logo in the corner is some 90 pixels wide on the disc, too few to
redraw. A larger picture of it is set in its place (white with alpha, any
size): `assets/logo.png` of this plugin, or the player's own with `--logo`: its largest connected shape is fitted to
where the old logo stood, and what lies around that shape (spatter) is kept
as far as the room up to the next picture reaches.

The riders' silhouettes of the character screens are some 25 pixels wide
each. With `--silhouettes`, a drawing of the player's own is set in their
place: one picture of the whole strip as the texture holds it (512 by 92
on the disc), an SVG (drawn with `rsvg-convert`) or a PNG. The rest of
that texture is a photograph and is only enlarged.

With `--mountain`, a drawing takes the place of the mountain behind the
menus (the whole texture, square). The mountain is see-through in places:
how see-through stays as the disc has it, the drawing gives the colours.

The pack is made on the player's machine from their own disc's textures;
of the game's pictures only the logo in `assets/` comes with the plugin
(see the README on that). Needs Pillow and numpy.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

SCALE = 4
#: The corner logo that comes with the plugin; `--logo` takes its place.
LOGO = Path(__file__).resolve().parent.parent / "assets" / "logo.png"
PACK_NAME = "Fresh menu graphics"

#: Texture name -> (what it shows, colours kept in the redraw, has the logo).
#: The names are those of the USA disc; a texture the dump does not hold is
#: skipped and reported.
TARGETS = {
    "a4808d4094b31104": ("logo and the big 3", 64, True),
    "281a62fdcd2cfc84": ("mountain", 48, False),
    "a562e6ce8b447d04": ("mountain", 48, False),
    "230aaeeb08434d92": ("arrows and icons", 96, False),
    "a05332bbc65ace12": ("arrows and icons", 96, False),
}


#: Texture name -> where the riders' silhouettes stand in it (left, top,
#: right, bottom).
SILHOUETTES = {
    "79fe91c94bf34dfd": ("riders' silhouettes", (0, 420, 512, 512)),
}


def drawing(path: Path, size: tuple[int, int]):
    """The picture at `path` at `size`: an SVG is drawn, a PNG resized."""
    import io
    import subprocess

    from PIL import Image

    if path.suffix.lower() != ".svg":
        return Image.open(path).convert("RGBA").resize(size, Image.LANCZOS)
    try:
        png = subprocess.run(
            ["rsvg-convert", "-w", str(size[0]), "-h", str(size[1]), str(path)],
            check=True, capture_output=True,
        ).stdout
    except FileNotFoundError:
        raise RuntimeError("drawing an SVG needs rsvg-convert (librsvg)") from None
    except subprocess.CalledProcessError as e:
        raise RuntimeError(f"rsvg-convert could not draw {path}: {e.stderr.decode(errors='replace').strip()}") from None
    return Image.open(io.BytesIO(png)).convert("RGBA").resize(size, Image.LANCZOS)


def with_silhouettes(original, picture: Path, box: tuple[int, int, int, int], scale: int = SCALE):
    """`original` enlarged, with the drawing at `picture` over `box`."""
    from PIL import Image

    out = original.resize((original.width * scale, original.height * scale), Image.BICUBIC)
    place = tuple(v * scale for v in box)
    out.paste((0, 0, 0, 0), place)
    out.paste(drawing(picture, (place[2] - place[0], place[3] - place[1])), place[:2])
    return out


def with_mountain(original, picture: Path, scale: int = SCALE):
    """`original` enlarged, in the colours of the drawing at `picture`
    where that has any, and as see-through as the original."""
    from PIL import Image

    size = (original.width * scale, original.height * scale)
    out = original.resize(size, Image.BICUBIC)
    alpha = out.getchannel("A")
    drawn = drawing(picture, size)
    out.paste(drawn, (0, 0), drawn.getchannel("A").point(lambda v: 255 if v >= 128 else 0))
    out.putalpha(alpha)
    return out


def redraw(im, scale: int = SCALE, colours: int = 64, smooth: float = 0.35):
    """`im` `scale` times larger with smooth outlines (see the module text).
    `smooth` is how far an outline is smoothed, in pixels of `im`: more
    takes the steps out of slanted edges and rounds corners and thin
    parts."""
    import numpy as np
    from PIL import Image, ImageFilter

    rgba = np.asarray(im.convert("RGBA")).astype(np.int32)
    h, w, _ = rgba.shape
    flat = rgba.reshape(-1, 4).copy()
    flat[flat[:, 3] < 24] = 0  # clear is one colour
    uniq, counts = np.unique(flat, axis=0, return_counts=True)
    palette = uniq[np.argsort(-counts)][:colours]
    weight = np.array([1, 1, 1, 2])  # alpha counts double
    label = np.empty(len(flat), dtype=np.int32)
    for at in range(0, len(flat), 8192):  # in parts: the table is large
        part = flat[at:at + 8192, None, :] - palette[None, :, :]
        label[at:at + 8192] = ((part * weight) ** 2).sum(axis=2).argmin(axis=1)
    label = label.reshape(h, w)
    # At twice the wanted size, halved at the end, for soft edges.
    big = scale * 2
    best = np.full((h * big, w * big), -1.0, dtype=np.float32)
    out = np.zeros((h * big, w * big), dtype=np.int32)
    for k in range(len(palette)):
        if not (label == k).any():
            continue
        mask = Image.fromarray(((label == k) * 255).astype(np.uint8))
        soft = mask.resize((w * big, h * big), Image.BICUBIC).filter(ImageFilter.GaussianBlur(big * smooth))
        area = np.asarray(soft, dtype=np.float32)
        wins = area > best
        best[wins] = area[wins]
        out[wins] = k
    full = palette[out].astype(np.float32)
    # Halved with the colours weighted by alpha, so clear does not darken edges.
    alpha = full[..., 3:4] / 255
    pre = np.concatenate([full[..., :3] * alpha, full[..., 3:4]], axis=2)
    small = pre.reshape(h * scale, 2, w * scale, 2, 4).mean(axis=(1, 3))
    a = small[..., 3:4]
    rgb = np.where(a > 0, small[..., :3] / np.maximum(a / 255, 1e-6), 0)
    return Image.fromarray(np.concatenate([rgb, a], axis=2).clip(0, 255).astype(np.uint8), "RGBA")


def logo_room(alpha) -> tuple[tuple[int, int, int, int], int]:
    """Where the logo stands in its texture, and the row the next picture
    starts at: the logo is the first run of rows that hold anything.
    `((left, top, right, bottom), next_row)`, ends not included."""
    import numpy as np

    rows = np.where(alpha.max(axis=1) > 0)[0]
    if len(rows) == 0:
        raise ValueError("the texture is empty")
    breaks = np.where(np.diff(rows) > 1)[0]
    bottom = int(rows[breaks[0]]) + 1 if len(breaks) else int(rows[-1]) + 1
    next_row = int(rows[breaks[0] + 1]) if len(breaks) else alpha.shape[0]
    cols = np.where(alpha[int(rows[0]):bottom].max(axis=0) > 0)[0]
    return (int(cols[0]), int(rows[0]), int(cols[-1]) + 1, bottom), next_row


def main_shape(alpha) -> tuple[int, int, int, int]:
    """The bounds of a logo picture's body, without the spatter around it:
    the columns and the rows that are filled at least a quarter as much as
    the fullest one."""
    import numpy as np

    solid = alpha >= 128
    if not solid.any():
        raise ValueError("the logo picture is empty")
    cols, rows = solid.sum(axis=0), solid.sum(axis=1)
    xs, ys = np.nonzero(cols * 4 >= cols.max())[0], np.nonzero(rows * 4 >= rows.max())[0]
    return int(xs[0]), int(ys[0]), int(xs[-1]) + 1, int(ys[-1]) + 1


def with_logo(big, original, logo, scale: int = SCALE):
    """`big` (the redrawn texture) with `logo` where the old logo stood."""
    import numpy as np
    from PIL import Image

    box, next_row = logo_room(np.asarray(original.convert("RGBA"))[..., 3])
    logo = logo.convert("RGBA")
    shape = main_shape(np.asarray(logo)[..., 3])
    room_w, room_h = (box[2] - box[0]) * scale, (box[3] - box[1]) * scale
    by = min(room_w / (shape[2] - shape[0]), room_h / (shape[3] - shape[1]))
    size = (max(1, round(logo.width * by)), max(1, round(logo.height * by)))
    small = logo.resize(size, Image.LANCZOS)
    # The shape's middle on the old logo's middle.
    x = round((box[0] + box[2]) * scale / 2 - (shape[0] + shape[2]) * by / 2)
    y = round((box[1] + box[3]) * scale / 2 - (shape[1] + shape[3]) * by / 2)
    out = big.copy()
    band = next_row * scale
    out.paste((0, 0, 0, 0), (0, 0, out.width, band))
    layer = Image.new("RGBA", (out.width, band), (0, 0, 0, 0))
    layer.paste(small, (x, y))
    out.paste(layer, (0, 0))
    return out


def build(dump: Path, out: Path, logo: Path | None = None, silhouettes: Path | None = None,
          mountain: Path | None = None) -> tuple[list[str], list[str]]:
    """Write the pack to `out` from the textures in `dump`. Returns the
    names written and the names the dump does not hold."""
    from PIL import Image

    if logo is None and LOGO.is_file():
        logo = LOGO
    textures = out / "textures"
    textures.mkdir(parents=True, exist_ok=True)
    made, missing = [], []
    for name, (what, colours, has_logo) in TARGETS.items():
        src = dump / f"{name}.png"
        if not src.is_file():
            missing.append(name)
            continue
        original = Image.open(src).convert("RGBA")
        if mountain is not None and what == "mountain":
            big = with_mountain(original, mountain)
        else:
            big = redraw(original, SCALE, colours)
        if has_logo and logo is not None:
            big = with_logo(big, original, Image.open(logo))
        big.save(textures / f"{name}.png")
        made.append(name)
    labels = {name: what for name, (what, _, _) in TARGETS.items()}
    for name, (what, box) in SILHOUETTES.items() if silhouettes is not None else ():
        src = dump / f"{name}.png"
        if not src.is_file():
            missing.append(name)
            continue
        with_silhouettes(Image.open(src).convert("RGBA"), silhouettes, box).save(textures / f"{name}.png")
        made.append(name)
        labels[name] = what
    targets = "".join(f'{name} = "{labels[name]}"\n' for name in made)
    (out / "manifest.toml").write_text(
        f'name = "{PACK_NAME}"\nauthor = "fresh-menu"\nversion = "1.0.0"\nkind = "upscale"\n\n[targets]\n{targets}'
    )
    return made, missing


def main() -> int:
    args = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    args.add_argument("--dump", type=Path, required=True, help="folder of the game's textures by name")
    args.add_argument("--out", type=Path, required=True, help="pack folder to write")
    args.add_argument("--logo", type=Path, help="picture for the corner logo, in place of the plugin's")
    args.add_argument("--silhouettes", type=Path, help="drawing of the riders' silhouettes (SVG or PNG)")
    args.add_argument("--mountain", type=Path, help="drawing of the mountain behind the menus (SVG or PNG)")
    opt = args.parse_args()
    try:
        import numpy  # noqa: F401
        import PIL  # noqa: F401
    except ImportError as e:
        print(f"[fresh-menu] the menu graphics need Pillow and numpy ({e})", file=sys.stderr)
        return 2
    if opt.logo is not None and not opt.logo.is_file():
        print(f"[fresh-menu] no logo picture at {opt.logo}", file=sys.stderr)
        return 2
    if opt.silhouettes is not None and not opt.silhouettes.is_file():
        print(f"[fresh-menu] no silhouettes drawing at {opt.silhouettes}", file=sys.stderr)
        return 2
    if opt.mountain is not None and not opt.mountain.is_file():
        print(f"[fresh-menu] no mountain drawing at {opt.mountain}", file=sys.stderr)
        return 2
    try:
        made, missing = build(opt.dump, opt.out, opt.logo, opt.silhouettes, opt.mountain)
    except RuntimeError as e:
        print(f"[fresh-menu] {e}", file=sys.stderr)
        return 1
    if not made:
        print(f"[fresh-menu] none of the menu textures is in {opt.dump}: read the disc's textures first", file=sys.stderr)
        return 1
    note = f", {len(missing)} not in the dump" if missing else ""
    print(f"[fresh-menu] {len(made)} menu pictures redrawn{note}")
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""Make the custom boards from the user's SSX 3 disc and the launcher's designs.

Inputs (environment):
- `SSX3_BASE_DISC`: the SSX 3 disc image.
- `SSX3_PLUGIN_OUT`: this plugin's cache folder.
- `S2X3_BOARDS`: the launcher's `export.json` (optional: without it, or with
  no designs, only the preview material is written).

`export.json`: `{"version": 2, "designs": [{"slot": 0, "name": "...",
"riders": [3, 0], "shape": "standard", "bindings": "#2f8fd4", "w": 512,
"h": 121, "top": "<path>", "base": "<path>"}]}`. `top` and `base` are RGBA
pictures of w x h, lying, nose on the left, each face as seen from its side;
`shape` is one of `models.SHAPES`, `bindings` a colour or "" for the
template's own. Version 1 designs (48x128 faces, nose up, standard shape)
are still read.

Writes, into the cache only:
- `overlay/DATA/CHAR/BOLTPS2.DAT`: the gear database with one entry per
  design and rider, appended after the rider's own entries in slot order;
- `overlay/DATA/CHAR/<RIDER>TXP.BIG`: the rider's texture archive with the
  boards' textures added (only riders that get a board);
- `boards.txt`: the first custom id, for the plugin's code;
- `preview/`: per rider its stock boards' textures as PNG and `riders.json`,
  and `models.json` (each shape's proportions, outline and triangles) with
  `shapes/<shape>.png` (the texture its hardware uses), for the launcher's
  editor;
- `ready`.

Everything is built in `staging/` first and moved into place only when it all
worked, so a failed run leaves the boards that were in the game as they were.
"""
from __future__ import annotations

import json
import os
import shutil
import struct
import sys
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tools"))
import boards  # noqa: E402
import disc  # noqa: E402
import models  # noqa: E402

TAG = "[custom-boards]"
#: The riders in the game's order, as the launcher names them.
RIDER_NAMES = ["Moby", "Kaori", "Allegra", "Mac", "Zoe", "Griff", "Elise", "Nate", "Psymon", "Viggo"]
#: Custom ids at most (slots); the save keeps every id's state.
MAX_SLOTS = 40
#: Whose boards the editor's shapes are read from (Mac).
PREVIEW_RIDER = 3


class PrepareError(Exception):
    pass


def png(width: int, height: int, rgba: list[tuple]) -> bytes:
    raw = b"".join(b"\0" + bytes(v for p in rgba[y * width:(y + 1) * width] for v in p) for y in range(height))

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)

    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def split_path(texture: str) -> tuple[str, str]:
    """`data/char/mactxp.big|mac_bord_A01.ssh` -> (`MACTXP.BIG`, `mac_bord_A01.ssh`)."""
    if "|" not in texture:
        raise boards.FormatError(f"{texture}: not an archive member")
    archive, member = texture.split("|", 1)
    return archive.rsplit("/", 1)[-1].upper(), member


def parse_colour(text: str, name: str) -> tuple[int, int, int] | None:
    if not text:
        return None
    t = text.lstrip("#")
    if len(t) != 6 or any(c not in "0123456789abcdefABCDEF" for c in t):
        raise PrepareError(f"'{name}': '{text}' is not a colour")
    return tuple(int(t[i:i + 2], 16) for i in (0, 2, 4))


def face_pictures(d: dict) -> tuple[models.Picture, models.Picture]:
    top, base = Path(d["top"]).read_bytes(), Path(d["base"]).read_bytes()
    if "w" not in d:
        return models.legacy_picture(top), models.legacy_picture(base)
    w, h = d["w"], d["h"]
    if not (isinstance(w, int) and isinstance(h, int) and 0 < w <= 2048 and 0 < h <= 2048):
        raise boards.FormatError("bad picture size")
    if len(top) != w * h * 4 or len(base) != w * h * 4:
        raise boards.FormatError("the pictures do not have the size the design names")
    return models.Picture(w, h, top), models.Picture(w, h, base)


class Shapes:
    """The board models off the disc, read once each."""

    def __init__(self, iso: Path, db: boards.Database):
        self.iso, self.db = iso, db
        self.archive: boards.Archive | None = None
        self.cache: dict[tuple, models.Shape] = {}

    def board(self, rider: int, shape: str) -> bytes:
        b = self.db.shape_board(rider, models.SHAPES[shape][0])
        if b is None:
            raise PrepareError(f"{RIDER_NAMES[rider]} has no {models.SHAPES[shape][1].lower()} board to copy")
        return b

    def get(self, rider: int, shape: str) -> models.Shape:
        files = tuple(p.rsplit("|", 1)[-1] for p in self.db.model_files(rider, self.board(rider, shape)))
        if files not in self.cache:
            if self.archive is None:
                try:
                    self.archive = boards.Archive.parse(disc.read_file(self.iso, "DATA/CHAR/MDLPS2.BIG", limit=64 << 20))
                except (disc.FormatError, boards.FormatError) as e:
                    raise PrepareError(f"MDLPS2.BIG on the SSX 3 disc: {e}") from e
            try:
                tris = [models.model_triangles(self.archive.get(f)) for f in files]
            except (KeyError, boards.FormatError) as e:
                raise PrepareError(f"the board model {files}: {e}") from e
            self.cache[files] = models.Shape.of(*tris)
        return self.cache[files]


def load_designs(path: str | None) -> list[dict]:
    if not path:
        return []
    try:
        data = json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError) as e:
        raise PrepareError(f"cannot read the board designs ({path}): {e}") from e
    designs = data.get("designs", [])
    slots = set()
    for d in designs:
        name = d.get("name", "")
        try:
            d["name"] = boards.check_name(name)
        except boards.FormatError as e:
            raise PrepareError(str(e)) from e
        slot = d.get("slot")
        if not isinstance(slot, int) or not 0 <= slot < MAX_SLOTS or slot in slots:
            raise PrepareError(f"'{name}': invalid slot {slot}")
        slots.add(slot)
        riders = d.get("riders") or []
        if not riders or any(r not in boards.RIDERS for r in riders):
            raise PrepareError(f"'{name}': choose at least one rider")
        d["shape"] = d.get("shape") or "standard"
        if d["shape"] not in models.SHAPES:
            raise PrepareError(f"'{name}': unknown board shape '{d['shape']}'")
        d["bindings"] = parse_colour(d.get("bindings") or "", name)
    return sorted(designs, key=lambda d: d["slot"])


def write_preview(iso: Path, db, folder: Path) -> tuple[dict, "Shapes"]:
    """What the editor shows into `folder`: each rider's stock standard
    boards as PNG and the free slots (`riders.json`), each shape's model
    and bindings texture (`models.json`, `shapes/`). Returns the riders'
    texture archives and the shapes, for the boards to reuse."""
    first = db.ids
    # Per rider: archive and stock boards.
    archives: dict[str, boards.Archive] = {}
    riders_info = []
    for r in boards.RIDERS:
        arch_name, starter = split_path(db.starter_texture(r))
        if arch_name not in archives:
            try:
                archives[arch_name] = boards.Archive.parse(disc.read_file(iso, f"DATA/CHAR/{arch_name}", limit=64 << 20))
            except (disc.FormatError, boards.FormatError) as e:
                raise PrepareError(f"{arch_name} on the SSX 3 disc: {e}") from e
        arch = archives[arch_name]
        rider_dir = folder / str(r)
        rider_dir.mkdir()
        stock = []
        for e in db.boards(r):
            if db.ident(e) >= first:
                continue
            a, member = split_path(db.texture(e))
            if a != arch_name:
                continue
            try:
                tex = boards.Texture.parse(arch.get(member))
            except boards.FormatError:
                continue  # a special shape (not 128x128 standard): not offered
            if not member.lower().split("_bord_")[-1].startswith("a"):
                continue  # special shapes use other layouts
            file = f"{db.ident(e)}.png"
            # opaque: the alpha is the board's gloss, not see-through
            (rider_dir / file).write_bytes(png(boards.SIZE, boards.SIZE, [c[:3] + (255,) for c in tex.rgba]))
            stock.append({"id": db.ident(e), "name": db.string(struct.unpack_from("<I", e, 0x14)[0]), "file": file})
        riders_info.append({"rider": r, "name": RIDER_NAMES[r], "free": db.free_slots(r), "boards": stock,
                            "template": f"{db.ident(db.boards(r)[0])}.png"})
    (folder / "riders.json").write_text(json.dumps({"first": first, "riders": riders_info}, indent=1))

    # The shapes for the editor, from Mac's boards (the others' are the same
    # models, the surfboard mirrored, which the editor's view does not show).
    shapes = Shapes(iso, db)
    (folder / "shapes").mkdir()
    shape_info = []
    for key, (letter, label) in models.SHAPES.items():
        try:
            info = shapes.get(PREVIEW_RIDER, key).preview()
            arch_name, member = split_path(db.texture(shapes.board(PREVIEW_RIDER, key)))
            tex = boards.Texture.parse(archives[arch_name].get(member))
        except (PrepareError, boards.FormatError, KeyError) as e:
            print(f"{TAG} the {label.lower()} shape is not offered: {e}", file=sys.stderr)
            continue
        (folder / "shapes" / f"{key}.png").write_bytes(
            png(boards.SIZE, boards.SIZE, [c[:3] + (255,) for c in tex.rgba]))
        shape_info.append({"key": key, "name": label, "texture": f"shapes/{key}.png", **info})
    (folder / "models.json").write_text(json.dumps({"shapes": shape_info}))
    return archives, shapes


def prepare(iso: Path, out: Path, export: str | None) -> None:
    designs = load_designs(export)
    try:
        db = boards.Database.parse(disc.read_file(iso, "DATA/CHAR/BOLTPS2.DAT", limit=4 << 20))
    except (disc.FormatError, boards.FormatError) as e:
        raise PrepareError(f"the SSX 3 disc's gear database: {e}") from e
    first = db.ids

    for d in designs:
        for r in d["riders"]:
            need = sum(1 for e in designs if r in e["riders"])
            if need > db.free_slots(r):
                raise PrepareError(f"'{d['name']}' for {RIDER_NAMES[r]}: no free save slot "
                                   f"({db.free_slots(r)} boards at most for this rider)")

    stage = out / "staging"
    if stage.exists():
        shutil.rmtree(stage)
    (stage / "overlay").mkdir(parents=True)
    (stage / "preview").mkdir()
    archives, shapes = write_preview(iso, db, stage / "preview")

    changed: set[str] = set()
    for d in designs:
        try:
            top, base = face_pictures(d)
        except (OSError, KeyError, boards.FormatError) as e:
            raise PrepareError(f"'{d['name']}': its picture is missing or broken ({e}); open it in the editor once") from e
        ident = first + d["slot"]
        layers: dict[int, dict] = {}
        for r in sorted(d["riders"]):
            arch_name, starter = split_path(db.starter_texture(r))
            prefix = starter.lower().split("_bord_")[0]
            member = f"{prefix}_bord_s2x3_{d['slot']:02d}.ssh"
            src = shapes.board(r, d["shape"])
            src_arch, src_member = split_path(db.texture(src))
            if src_arch != arch_name:
                raise PrepareError(f"{RIDER_NAMES[r]}'s {d['shape']} board is in another archive")
            shape = shapes.get(r, d["shape"])
            template = boards.Texture.parse(archives[arch_name].get(src_member))
            if id(shape) not in layers:  # the same model for most riders: bake once
                layers[id(shape)] = models.faces_layer(shape, top, base)
            layer = layers[id(shape)]
            archives[arch_name].add(member, models.board_texture(template, shape, layer, d["bindings"]))
            db.append_board(r, ident, d["name"], f"data/char/{arch_name.lower()}|{member}", src)
            changed.add(arch_name)
        print(f"{TAG} {d['name']}: {', '.join(RIDER_NAMES[r] for r in sorted(d['riders']))}", flush=True)

    if designs:
        char = stage / "overlay" / "DATA" / "CHAR"
        char.mkdir(parents=True)
        (char / "BOLTPS2.DAT").write_bytes(db.build())
        for name in sorted(changed):
            (char / name).write_bytes(archives[name].build())
    (stage / "boards.txt").write_text(f"# custom boards (written by prepare)\nfirst={first}\n")
    # What is in the game now, for the launcher ("changes not in the game").
    (stage / "applied.json").write_text(json.dumps({"designs": [
        {k: d.get(k) for k in ("id", "slot", "name", "riders", "hash")} for d in designs]}, indent=1))

    # Swap in.
    for item in ("overlay", "preview", "boards.txt", "applied.json"):
        target = out / item
        if target.is_dir():
            shutil.rmtree(target)
        elif target.exists():
            target.unlink()
        os.replace(stage / item, target)
    shutil.rmtree(stage)
    (out / "ready").write_text("")
    print(f"{TAG} {len(designs)} board{'' if len(designs) == 1 else 's'} in the game, ids from {first}", flush=True)


def prepare_preview(iso: Path, out: Path, db=None) -> None:
    """Only the editor's preview, for the launcher before the first apply:
    stages `preview/` and swaps it in. The boards in the game (`overlay/`,
    `boards.txt`, `applied.json`, `ready`) stay as they are; a failed run
    keeps the old preview."""
    if db is None:
        try:
            db = boards.Database.parse(disc.read_file(iso, "DATA/CHAR/BOLTPS2.DAT", limit=4 << 20))
        except (disc.FormatError, boards.FormatError) as e:
            raise PrepareError(f"the SSX 3 disc's gear database: {e}") from e
    stage = out / "preview-staging"
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)
    try:
        write_preview(iso, db, stage)
    except BaseException:
        shutil.rmtree(stage, ignore_errors=True)
        raise
    target = out / "preview"
    if target.exists():
        shutil.rmtree(target)
    os.replace(stage, target)
    print(f"{TAG} preview ready", flush=True)


def keep_previous(out: str | None) -> None:
    """A failed run leaves the boards of the last good one: the engine took
    the `ready` mark away before it started us, so it goes back."""
    if out and (Path(out) / "boards.txt").is_file() and (Path(out) / "overlay").is_dir():
        (Path(out) / "ready").write_text("custom-boards (previous boards kept)\n")
        print(f"{TAG} the boards from the last apply stay in the game", file=sys.stderr)


def main() -> int:
    preview_only = os.environ.get("S2X3_BOARDS_PREVIEW") == "1"
    # A preview run never takes the boards out of the game: nothing to restore.
    out = None if preview_only else os.environ.get("SSX3_PLUGIN_OUT")
    try:
        if preview_only:
            prepare_preview(Path(os.environ["SSX3_BASE_DISC"]), Path(os.environ["SSX3_PLUGIN_OUT"]))
            return 0
        prepare(Path(os.environ["SSX3_BASE_DISC"]), Path(os.environ["SSX3_PLUGIN_OUT"]), os.environ.get("S2X3_BOARDS"))
    except KeyError as missing:
        print(f"{TAG} {missing} is not set: run `ssx3 plugins prepare custom-boards`", file=sys.stderr)
        return 2
    except PrepareError as e:
        print(f"{TAG} error: {e}", file=sys.stderr)
        keep_previous(out)
        return 1
    except (disc.FormatError, boards.FormatError, OSError) as e:
        print(f"{TAG} error: {e}", file=sys.stderr)
        keep_previous(out)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

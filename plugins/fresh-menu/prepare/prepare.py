"""Make the fresher menu layouts from the user's SSX 3 disc.

Reads the four layout files of the disc and writes them with their colours
changed (tools/lui.py), once for every choice of the three colour parts:
`variants/<name>/DATA/UI/`, where the name has a letter per part ("cpsr":
all). The rows part makes the front end's white text white on screen
(FE.LUI); the rows of the in-game menus' lists (OV.LUI) keep the game's
colours (`ROW_COLOURS`). The plugin's code serves the variant the player chose. Everything
written is derived from that disc and stays in the cache.
"""
from __future__ import annotations

import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tools"))
import disc  # noqa: E402
import lui  # noqa: E402

#: Front end, in-game menus, and the two loading screens' layouts.
FILES = ["FE.LUI", "OV.LUI", "FL.LUI", "GL.LUI"]


def prepare(ssx3_iso: Path, out: Path) -> None:
    originals = {name: disc.read_file(ssx3_iso, f"DATA/UI/{name}", limit=4 << 20) for name in FILES}
    for variant in lui.variants():
        target = out / "variants" / variant / "DATA" / "UI"
        target.mkdir(parents=True, exist_ok=True)
        change, total = lui.change_for(variant), 0
        for name, original in originals.items():
            text = "r" in variant
            # The rows of the in-game lists stay as the game has them (black,
            # the selected one white): recoloured, they did not match the
            # lists the tool cannot find. `ROW_COLOURS` brings them back.
            data, changed = lui.recoloured(original, change, rows=ROW_COLOURS and text and name == ROWS_FILE,
                                           white=text and name == WHITE_FILE, tab="s" in variant)
            (target / name).write_bytes(data)
            total += changed
        print(f"[fresh-menu] variant {variant}: {total} screens recoloured")
    # The engine counts a plugin's overlay folder as its content: it stays,
    # empty, and tells the code where this cache folder is.
    (out / "overlay").mkdir(parents=True, exist_ok=True)
    stale = out / "overlay" / "DATA"
    if stale.exists():
        import shutil
        shutil.rmtree(stale)
    (out / "ready").write_text("")


#: Off: the in-game lists' rows are not recoloured (see `prepare`).
ROW_COLOURS = False
#: The layout file whose lists would get the rows part: the in-game menus.
ROWS_FILE = "OV.LUI"
#: The layout file whose white text is drawn grey and is made white: the
#: front end. The in-game menus draw white text white.
WHITE_FILE = "FE.LUI"


def main() -> int:
    try:
        prepare(Path(os.environ["SSX3_BASE_DISC"]), Path(os.environ["SSX3_PLUGIN_OUT"]))
    except KeyError as missing:
        print(f"[fresh-menu] {missing} is not set: run `ssx3 plugins prepare fresh-menu`", file=sys.stderr)
        return 2
    except (disc.FormatError, lui.FormatError, OSError) as error:
        print(f"[fresh-menu] {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())

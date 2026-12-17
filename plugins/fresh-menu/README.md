# fresh-menu

SSX 3's menus with fresher colours: the same hues, more saturated and a
little brighter, a clear orange for the selected row in place of its brown,
and lighter see-through panels, and white text that is really white. The
colours are made from your own SSX 3 disc. The rows of the in-game menus
keep the game's colours (black, the selected one white).

## What it changes

The colours of the menu layouts `DATA/UI/FE.LUI` (front end), `OV.LUI`
(in-game menus), `FL.LUI` and `GL.LUI` (loading screens). Greys, white,
black and the dark text colours stay. Pictures (the big 3, the orange
frame, the mountain, the icons' shapes) and the font are textures: the
layouts do not change them. The pictures are redrawn sharper by a separate
texture pack (see "Pictures" below); the font is the HUD plugin's.

The in-game menus' rows stay as the game colours them. An earlier state
made them white and the selected one orange; it was taken out because it
did not reach every list and looked inconsistent. The code for it is kept,
switched off:

- the pause menu colours its rows in the game's program: `src/lib.rs`
  replaces them there, unless `SSX3_FRESH_MENU_ROWS=0` (the s2X3 launcher
  always sets it);
- the menus opened from the pause menu (audio, options, ...) keep their rows
  in the layout: `tools/lui.py` finds them (`row_places`), and
  `ROW_COLOURS = False` in `prepare/prepare.py` leaves them alone.

## Parts and variants

There are four parts, each on its own switch:

| Part | Letter | What |
| --- | --- | --- |
| colours | `c` | every colour more saturated and a little brighter |
| panels | `p` | the dark see-through panels lighter |
| selection | `s` | the selected row's brown a clear orange; on the event select screen the frame's tab reaches further up, so the first row's bar meets its straight side and not its slant |
| rows | `r` | text: the front end's white text white on screen (the in-game menu rows are not changed, see above) |

The importer writes the layout files once per choice of parts, to
`<cache>/variants/<letters>/DATA/UI/` (`cpsr`: all four). The plugin's own
overlay folder stays empty: what starts the game chooses a variant with
`SSX3_DATA_OVERLAY_DIR=<cache>/variants/<letters>`. The s2X3 launcher sets
it from its Menu tab, together with `SSX3_FRESH_MENU_ROWS=0`.

The front end draws text at four fifths of its colour, so its white text
(titles, the selected row) is light grey on screen, with or without this
plugin. A colour value above 255 is taken as it is: the rows part writes
318 for white text in `FE.LUI`, which is white on screen. Only text
widgets get it (class 23); a picture's colour wraps and turns dark, and so
does text in the in-game menus, which draw white as white.

`tools/lui.py` documents the format: a screen's widgets and layout records, where a layout keeps its colours and
how a changed file keeps its tables.

## State

Looked at in scripted runs: the main menu, Select Character, Select Peak
and the pause menu with its quit dialog, with the other plugins loaded, and
by the owner in the game. The row detection also finds lists in nine other in-game
screens that have not been looked at. The other screens, animations and
transitions have not been looked at either. Rows that the game greys out
stay grey. The changed files are about three times the size of the disc's
(they are stored uncompressed); the fifteen variants take about 32 MB.

## Tests

```sh
cd tools && python3 -m unittest
```

The Rust test in `src/lib.rs` cannot be run on its own (the crate builds
only inside the engine's plugin build).

## Pictures

`tools/graphics.py --dump <dir> --out <pack dir> [--logo <png>]` writes the
menus' flat pictures (the big 3, the mountain, arrows and icons) four times
larger with smooth outlines, as a texture pack: files named after the
engine's texture names, for its replacement folder. It reads the textures
from a dump (`ssx3 dump-textures`), so nothing of the game is shipped; the
names in its table are those of the USA disc. The corner logo is too small
on the disc to redraw: `assets/logo.png` takes its place, or the player's
own picture with `--logo`. `--silhouettes` and `--mountain` take drawings
(SVG or PNG) for the riders' silhouettes and the mountain behind the menus;
the launcher passes `menu-silhouettes.svg` and `menu-mountain.svg` from its
textures folder when they are there. The orange silhouettes are filled where
the white group under them is white and grown by about half a pixel, so no
white edge shows around them.
Needs Pillow and numpy, and `rsvg-convert` for an SVG.

`assets/logo.png` is the SSX 3 logo: a trademark and artwork of Electronic
Arts, not made by this project and not under its licence. It is here by the
project owner's decision (2026-12-15) and is the one picture of the game
that comes with the plugin. It is listed in s2X3's `.gitignore`, so it
stays on this machine and is not published with the source. Decide again
before it is: replace it with a drawing of our own, or make `--logo` the
only way.

The plugin itself does not use the pack: the engine has one replacement
folder, and the launcher owns it. s2X3 builds the pack ("Redraw" in the
Menu tab, switch "Pictures") and merges it with its other texture packs.

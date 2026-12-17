# custom-boards

Boards designed in the s2X3 launcher's board editor, as new boards in
SSX 3's **Lodge → Equip Gear → Boards** (the skate, surf, cardboard and
snowskate shapes under **Boards → Special**, like the game's own): owned
from the start, equippable, and kept on the memory card. Every rider chosen
in the editor gets the board.

Nothing here comes from the game. The board textures are made on your
machine from your own SSX 3 disc and the launcher's designs.

## How it works

`prepare/prepare.py` (run by `ssx3 plugins prepare custom-boards`, which the
launcher's **Apply to game** does) reads the designs from `S2X3_BOARDS`, an
`export.json` the launcher writes:

```json
{"version": 2, "designs": [
  {"id": "…", "slot": 0, "name": "Mac Attack", "riders": [0, 3],
   "shape": "surf", "bindings": "#2f8fd4", "w": 512, "h": 164,
   "hash": "…", "top": "/path/top.rgba", "base": "/path/base.rgba"}]}
```

`top` and `base` are `w` × `h` RGBA pictures in the board's proportions,
lying, nose on the left, each face as seen from its own side. `shape` is
`standard`, `skate`, `surf`, `cardboard` or `snowskate`; `bindings` a colour
for the standard board's bindings, or empty to keep the template's.
Version 1 designs (48 × 128 faces, nose up, standard shape) are still read.
For every design and rider it

- copies a plain board of that shape the rider owns (`Database.shape_board`)
  and appends the copy (id `first + slot`) after the rider's last entry in
  `DATA/CHAR/BOLTPS2.DAT`, with the new name and texture. The board's model
  rows go to the end of the rider's own run of rows: the game indexes those
  runs (`Bolts_BuildChildTables`), and a row outside it is not found, so the
  board would fall back to the standard model;
- reads the shape's two models from `DATA/CHAR/MDLPS2.BIG` (`tools/models.py`:
  the level of detail the equip screen and races show, triangle strips with
  positions, normals and texture coordinates), and lays the pictures over
  the deck: every texel of a face triangle averages 4 × 4 points of the
  picture, found through the triangle's position on the board. Rims take
  the top's colours; the bindings (standard board) are tinted with their
  light and shade if a colour is given;
- adds `<rider>_bord_s2x3_<slot>.ssh` to the rider's texture archive
  (`DATA/CHAR/<RIDER>TXP.BIG`): the template's texture with the design in it,
  128 × 128, 8 bit, the design quantised to 160 colours and the rest of the
  texture to the others, the gloss of the template's top face, colours at
  the PS2's half range.

Both files are served through the plugin's overlay. It also writes
`preview/` for the editor: each rider's stock standard boards as PNG and the
free slots per rider (`riders.json`), and each shape's proportions, outline,
triangles and texture resolution (`models.json`, read from Mac's boards)
with the texture its bindings use (`shapes/<shape>.png`). And
`applied.json` (what is in the game now). A failed run keeps the boards of
the last good one.

The Rust code (`src/lib.rs`) keeps the custom boards owned and makes them
behave like the game's own; its module comment explains the memory card
handling. In short:

- The card stays loadable without the plugin: it never stores a custom board
  as equipped; the rider's first own board stands in and the plugin puts the
  custom board back when the card is loaded.
- Slots are never reused by the launcher. When designs are deleted, a custom
  slot can still end up holding another board than before; it then starts
  over (owned, not equipped), so no board inherits another one's state.

With `S2X3_BOARDS_PREVIEW=1` it writes only `preview/` (through
`preview-staging/`), leaving the boards in the game alone: the launcher runs
that when the board editor opens before the first apply, so the 3D view is
there at once (about 3 s).

## Limits

- **Shapes.** Standard, skate, surf, cardboard and snowskate. The SSX3000 is
  a machine of many parts rather than a deck to draw on; it is not offered.
  Only the standard board has bindings to colour.
- **128 × 128.** Larger textures render garbled in the game. A face gets
  about 130 × 47 texels on the standard board, 130 × 38 on the snowskate.
- **Psymon** has no plain standard board (his pick their model by his
  outfit); his custom standard boards copy the usual template, as before.
- **Riders.** Up to 20 custom boards per rider (the save card's room is the
  real limit: 22 for Moby, more for everyone else); 40 save slots in all.
- **Names:** at most 20 characters from `A-Z a-z 0-9 ' ! & . -`.
- The equip screen's turning board shows the *equipped* board: equip a
  custom board to see it there.

## Tests

```sh
cd tools && python3 -m unittest
```

The Rust tests run through the engine's plugin build
(`cargo test --manifest-path target/ssx3-custom/Cargo.toml -p ssx3-plugin-custom-boards`).

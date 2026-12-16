# Board editor: custom boards for SSX 3

Status: design, 2026-12-15. Local work, not published.

## Intent

Players design their own snowboards in the launcher and ride them in the game.
A custom board is a new board in SSX 3's Equip Gear list, next to the rider's
own ones. Nothing of the game is replaced, and a memory card saved with a
custom board still loads in a game without the plugin.

The launcher is the tool for people who do not want to touch files: the editor
has to feel like part of the launcher (navy, glacier blue, snow white, signal
orange, angled panels, condensed uppercase headings), not like a dev tool.

## Goals

- Design a board in a visual editor: base colour, uploaded photos, stickers
  from a built-in library, text in several fonts. Every element can be moved,
  scaled, rotated, reordered, hidden, deleted. Top and base are designed
  separately.
- See what it will look like in the game before applying it (true proportions,
  bindings shown, the game's real resolution on demand).
- Choose which riders get the board.
- One "Apply to game" step; the board then appears in those riders' Equip Gear,
  owned, ready to equip.
- Several designs, kept between launcher sessions.

## Non-goals (this version)

- Special board shapes (skateboard, surfboard, snowskate, cardboard box,
  SSX 3000). See "Board models" below.
- Higher texture resolution than the game's own (see "Resolution").
- Changing board stats (all boards ride the same; the game shows no stats).
- Selling boards in the shop, prices, unlock rules.
- Sharing designs online.

## Anti-goals

- Touching or replacing the game's own boards or files on the disc.
- Breaking a memory card: a card saved with a custom board must load, with
  and without the plugin.
- Shipping game data: everything taken from the disc is made on the player's
  PC by the plugin's prepare step and stays in its cache.

## What is proven (2026-12-15, headless runs on the real game)

| Fact | Evidence |
| --- | --- |
| The gear database `DATA/CHAR/BOLTPS2.DAT` takes new entries when they are appended at the end of a rider's entries (inserting them among the boards shifts the save's per-rider slot states). | Save slot comparison; equip screen |
| A new entry is a board (category 4, parent 190) and appears in Equip Gear → Boards with its own name. | Screenshot |
| The plugin `custom-boards` marks the new boards owned, lets them be equipped, keeps one board equipped (stand-in trick for the game's checks), and unticks them when another board is chosen. | Equip and switch runs |
| Textures load only from the rider's own archive (`DATA/CHAR/<RIDER>TXP.BIG`): a new member in it works, a new archive does not. | File log |
| Board textures are SHPS, one 128×128 8-bit image, PS2-swizzled pixels, PSMT8 palette; an uncompressed file works. 256 and 512 pixel versions load but render garbled. | Equip screen |
| Standard board texture layout: x 0–47 base (mirrored when seen from below), x 48–95 top, x 96–127 bindings; y 0 is the nose. | Grid texture runs |
| Saving with a custom board equipped: the plugin writes the rider's first own board as equipped into the card and marks the custom one; loading with the plugin equips the custom board again; loading without the plugin shows the rider's own board equipped, no crash. | Save, reload with and without plugin |
| The custom board rides in the world with its texture. | Freeride frames |
| The board shape comes from the dependency row (190 standard, 192 skate, 194 surf, 196 cardboard, 198 snowskate, 200 SSX 3000), not from the texture. | Equip screen with rows changed |

Free save slots per rider: 525 minus the rider's database entries (fewest: Moby, 22).

## Board models

Every regular board of every rider uses the standard model (190; rider 8 via
its own wrapper entry, which leads to the same board). The special shapes use
irregular texture layouts (the surfboard maps its top diagonally across the
image, the skateboard adds a deck patch), each with its own model. Supporting
them means mapping each layout by grid runs and building a separate face
template and preview per shape.

Decision (builder's call, stated to the user): this version supports the
standard model only. The editor shows the shape as a choice with one entry
("Standard"), so a later version can add the surfboard without changing the
editor's structure. The special shapes are listed in ROADMAP as a follow-up.

## Resolution

The game's board texture is 128×128 for the whole board: each face gets
48×128 texels. That is low: a photo or small text becomes blocky. The editor
must be honest about this:

- The editing view renders at full quality (so editing is pleasant).
- A switch "Game resolution" shows the faces downsampled to 48×128 and
  scaled up with nearest-neighbour, exactly what the game will draw.
- The text tool warns when text is smaller than about 10 texels high.

A higher resolution through the engine's texture replacement pack is a
possible follow-up: replacement names depend on the texture's place in video
memory and cannot be computed offline; it would need a run with the texture
dump on. Not in this version.

## Architecture

Two parts, following AGENTS.md: the game-side code and the import live in a
plugin (`s2x3-pack/custom-boards`), the editor lives in the launcher. The
launcher never writes game files itself.

### Plugin `custom-boards` (s2x3-pack)

- **Code (Rust, done as a test, to be finished):** reads `boards.txt` (first
  custom id) from its content folder; ownership, equip stand-in, save/load
  swap. Remove the debug hook; doc comment states the slot count rule (raised
  to the database's count for every rider).
- **Prepare (Python 3, standard library only):**
  - Input: `SSX3_BASE_DISC` (SSX 3 disc), `SSX3_PLUGIN_OUT` (cache), and
    `S2X3_BOARDS` (path to the launcher's `boards/export.json`).
  - Reads `BOLTPS2.DAT` and, for each rider that gets at least one board,
    `<RIDER>TXP.BIG` from the disc.
  - For each design: one id (`first + slot`), one entry per chosen rider,
    copied from that rider's first standard board entry, appended after the
    rider's last entry; one dependency row copied likewise. The header's id
    count becomes `first + max slot + 1`.
  - Texture per design and rider: the rider's first standard board texture as
    template (header, gloss alpha, bindings strip x 96–127), the design's top
    and base faces (raw 48×128 RGBA, written by the launcher) placed at x 48
    and x 0 (base mirrored), quantised to 256 colours (median cut, pure
    Python), swizzled, written uncompressed as `<rider>_bord_s2x3_<slot>.ssh`
    into a copy of that rider's archive.
  - Output: `overlay/DATA/CHAR/BOLTPS2.DAT`, `overlay/DATA/CHAR/<RIDER>TXP.BIG`
    (only riders with boards), `boards.txt`, `ready`.
  - Fails with a readable message: disc missing, unknown database layout, a
    rider out of free save slots, a name with characters the game cannot draw.
- **Test (unittest):** database append keeps vanilla entries byte-identical and
  in place; swizzle round trip; palette slots; archive append; name check.

### Launcher

- **Storage:** `<data dir>/boards/`:
  - `designs.json`: list of designs `{id (uuid), slot, name, riders[], updated}`.
  - `<uuid>/design.json`: the layers (below); `<uuid>/assets/*`: copies of
    uploaded images; `<uuid>/thumb.png`; `<uuid>/top.rgba`, `<uuid>/base.rgba`
    (48×128 RGBA, rendered by the editor on save).
  - `export.json`: what the last "Apply" handed to prepare (designs, slots,
    riders, face paths). "Changes not applied" = designs.json differs from it.
- **Slots:** a design keeps its slot for its whole life; a new design takes the
  lowest free slot. At most 20 designs.
- **Commands:** `boards_state`, `boards_save`, `boards_delete`,
  `boards_duplicate`, `boards_import_image` (file dialog, copy into assets,
  returns a data URL), `boards_apply` (writes export.json, runs prepare, and
  the plugin build when the plugin's code is not built yet; progress like the
  Tricky tab), `boards_set_enabled`.
- **Launch:** when enabled and prepared, `custom-boards` is added to the
  plugin list (`ps2.rs`, like the menu plugin). If the plugin is missing or
  not prepared, the game starts without it and the tab says why.

### Design model (`design.json`)

```json
{
  "version": 1,
  "shape": "standard",
  "faces": {
    "top":  {"background": {"kind": "solid", "colors": ["#ff6a00"]}, "layers": [ ... ]},
    "base": {"background": {"kind": "linear", "colors": ["#0b1f3a", "#3a8dde"], "angle": 0}, "layers": [ ... ]}
  }
}
```

A layer: `{id, kind: image|sticker|text, x, y (centre, 0..1 of the face),
w (0..1 of face width), rotation (deg), opacity, visible, flip}` plus
`src` (image), `sticker` and `color` (sticker), `text, font, color, outline
{color, width}, weight` (text). Coordinates are in face space at true board
proportions, so the design does not depend on the screen size.

## Editor UX

New tab **BOARDS** after MENU. Three columns, the launcher's angled panels:

```
┌ BOARDS ──────────────────────────────────────────────────────────────────┐
│ MY BOARDS            │        [ TOP | BASE ]  [◻ Game resolution]        │ LAYERS          │
│ ┌────┐ ┌────┐        │   ┌──────────┐                                    │ ▣ TEXT "MAC"  👁 │
│ │thmb│ │thmb│        │   │  nose    │   ← board at true proportions,    │ ▣ Sticker star  │
│ └────┘ └────┘        │   │  ░░░░    │     bindings shown on TOP as      │ ▣ Photo 1       │
│ [+ NEW BOARD]        │   │ (binding)│     ghosted shapes                │ ▣ Background    │
│                      │   │          │                                    │─────────────────│
│ NAME [Mac Attack  ]  │   │ (binding)│                                    │ PROPERTIES      │
│ RIDERS (chips ×10)   │   │  tail    │                                    │ X Y SIZE ROT    │
│ IN GAME: 3 · applied │   └──────────┘                                    │ colour, font…   │
│ [APPLY TO GAME]      │ [+PHOTO] [+STICKER] [+TEXT] [BACKGROUND] [↶ ↷]    │                 │
└──────────────────────────────────────────────────────────────────────────┘
```

- **Library (left):** thumbnails (top and base side by side), new, duplicate,
  delete (confirm). Selecting a design opens it.
- **Canvas (middle):** the board outline at true proportions, the selected
  face. Selection box with corner handles (scale, proportional), a rotate
  handle, drag to move, centre snap lines (to the board's centre line and the
  middle). Content outside the outline is clipped. Bindings drawn as ghosted
  shapes on the top face. Drop image files onto the canvas.
- **Toolbar:** Add photo (file dialog, PNG/JPEG/WebP; several at once), Add
  sticker (popover grid of the library, recolourable), Add text, Background
  (solid or two-colour gradient), undo/redo.
- **Layers (right):** list with visibility toggle, drag to reorder, delete;
  properties of the selected layer: position, size, rotation, opacity, flip;
  sticker colour; text content, font, colour, outline.
- **Keyboard:** arrows nudge (Shift ×10), Delete, Ctrl+Z / Ctrl+Shift+Z,
  Ctrl+D duplicate layer.
- **Name:** up to 16 characters the game's font can draw (letters, digits,
  space, `' ! & . -`); checked as you type.
- **Riders:** ten chips; at least one; a rider without free slots is disabled
  with a tooltip.
- **Saving:** designs save automatically (debounced) after every change; the
  status line says "Saved". "Apply to game" is the only step that touches the
  game; it shows progress and ends with "In the game: N boards".
- **Empty state:** no plugin prepared yet → the tab explains in one sentence
  and offers "Set up" (prepare + build); the editor can be used before.
- **Failure paths:** every command error shows in the tab's status line in
  plain words (disc missing, image could not be read, out of slots, prepare
  failed with its log line).

### Stickers

A small library drawn for this project (SVG, CC0, in `apps/desktop/src/
stickers/`): star, burst, flame, lightning, snowflake, mountain, sun, wave,
heart, crown, skull, eye, arrow, checker, stripes, target, smiley, "s2X3".
Single-colour shapes (`fill="currentColor"`) so they take any colour.
No third-party art.

### Fonts

The launcher's bundled OFL fonts (Tomorrow Black Italic, Archie Pro Italic)
plus generic sans, serif, monospace. Text is rasterised by the editor, so the
game never needs the font.

## Rendering pipeline

1. The editor draws each face on an offscreen canvas at true board proportions
   (e.g. 300×1280), clipped to the outline.
2. On save it scales each face to 48×128 (high-quality downsampling) and
   writes RGBA; the base is mirrored by the prepare step, not the editor.
3. Prepare quantises, swizzles, packs.
4. The game-resolution preview uses the same 48×128 images.

## Testing

- Unit: prepare (Python unittest), launcher Rust (storage, slots, export,
  failure messages), plugin Rust (existing test).
- Headless game runs with a prepared overlay: two designs for two riders,
  equip screen screenshot shows the names and textures; save and reload with
  and without plugin.
- Launcher: `cargo test`, `cargo build` (workspace and desktop), editor in a
  browser preview with mocked commands (screenshots of the main states), then
  the real window.

## Left to the builder

- The board's true proportions (measure from a top-down frame).
- Binding ghost positions (measured: about 35 % and 63 % of the length).
- Debounce times, thumbnail size, exact layout breakpoints.

## Review outcome (independent critic, 2026-12-15)

Adopted; these override the sections above where they differ.

**Layout.** The BOARDS tab turns the page into one column (no Rig aside, like
setup mode), so the editor gets the full window. The board is drawn
horizontally, nose on the left (as the equip screen shows it): the face being
edited large, the other face small below it. A live **game preview** is always
visible beside the canvas: both faces at 48×128 after the same 160-colour
quantisation the import uses, scaled up without smoothing, with the rider's
real bindings and gloss once the plugin is set up. There is no "game
resolution" switch to find.

**Real bindings, stock boards.** The prepare step also exports, into its cache,
each rider's bindings strip and the decoded faces of the rider's standard
boards (PNG, written with zlib, no third-party modules). The editor uses them
for the preview (rider picker) and offers "Start from a stock board" in the
new-board dialog. Nothing decoded leaves the cache.

**Shape.** No dead dropdown: the shape is not shown while only the standard
board exists. Special shapes were mapped with grid textures (skate, surf,
snowskate): their layouts differ from the standard one, so they stay a
follow-up in ROADMAP. This is stated to the user.

**Fonts.** Six OFL display fonts are bundled (with their licences): the two
the launcher has plus Bungee, Black Ops One, Bangers, Pacifico, Monoton,
Russo One. No system fonts (designs must look the same on every PC). The
editor awaits `document.fonts.load` before drawing text.

**Stickers.** One style: bold flat shapes, 2 px-equivalent outline option,
two colours (fill, outline), grouped (Shapes, Nature, Symbols, Type). A PNG
with transparency is added as a photo layer and behaves like a sticker.

**Photos.** Import through the browser file input or drop; EXIF orientation
applied; downscaled to at most 2048 px and stored as JPEG/PNG; HEIC and
unreadable files get a plain message. Fit / Fill buttons.

**Editing.** Swatches from the launcher palette, hex field, two-colour
gradient with angle. Text: font, colour, outline, letter spacing, a live
"height in game: N texels" meter (red below 8). Layer actions: duplicate,
copy to the other face, centre horizontally / vertically, delete, hide,
reorder. Undo history per design (including background, reorder, delete),
cleared when another design is opened. Delete a design with an undo toast,
not a confirm dialog.

**Status.** One pill: *Not set up* / *Changes not in game* / *In the game
(N boards)* / *Off*. "Changes not in game" compares content hashes (faces,
name, riders) with what the last Apply exported. Apply re-renders every
face, is refused while the game runs ("Close the game to apply"), and ends
with "In the game: Equip Gear → Boards for Mac, Kaori, …".

**Saves (most serious risk).** Slots are never reused (monotonic, cap 40
ids; the 20-design limit is for designs alive at once). Prepare appends each
rider's custom entries in slot order. The plugin clears a custom slot's
flags whenever the id stored there is not the id it expects, so a shifted
board never inherits another board's owned/equipped/marked state; it is
then owned again by the plugin and equipped only if the player picks it.
Test: save with a custom board equipped, delete another design, re-apply,
reload.

**Apply is atomic.** Prepare builds into `<out>.new/` and swaps it in only
when everything succeeded; a failed Apply leaves the boards in the game as
they were. Errors name design and rider ("'Mac Attack' for Moby: no free
save slot"). The shared job runner gets neutral messages and its own log
(`boards.log`).

**Riders** default to all ten; a rider without room is shown disabled with
the reason in the line below the chips. "12 of 20 designs" is shown.

**Accessibility.** Everything the canvas does is also reachable through the
layer list and number fields; switches and chips carry `role` and
`aria-pressed`/`aria-checked`; visible focus; no animation.

Not adopted: three.js board mesh (nice-to-have), cropping (Fill + move covers
it), lock layer.

To verify during the build: a texture pack together with the plugin (do added
archive members shift other textures' replacement names?), mixed-case names
in the equip list, a photo design in the game.

## Implementation notes (2026-12-15)

What was built differs from the sections above in these points:

- **Files.** Editor: `apps/desktop/src/boards.js` (with its styles at the
  end of `style.css`); commands: `apps/desktop/src-tauri/src/boards.rs`;
  launch: `BOARDS_PLUGIN` in `crates/s2x3-engines/src/ps2.rs`, switch
  `tricky.boards` in the config (on by default). Designs live in
  `<saves>/../boards/`. Fonts: `apps/desktop/src/fonts/board/` (Bungee,
  Black Ops One, Bangers, Pacifico, Monoton, Russo One, each with its OFL)
  plus the launcher's Tomorrow; Archie Pro is not bundled (personal-use
  licence).
- **Stickers** are drawn as paths in `boards.js` (own shapes, CC0), not as
  separate SVG files: 29 in four groups (Shapes, Symbols, Nature, Patterns).
- **Preview.** "As the game draws it" shows both faces at 128 × 48, scaled
  up without smoothing. The 160-colour quantisation is not simulated; the
  difference is small next to the resolution.
- **Canvas.** The canvas reaches 90 units past the board on every side so
  the handles of a layer at the edge stay reachable; the rotate handle moves
  below or beside a layer when above would leave the canvas.
- **Colours.** The PS2 stores texture colours at half range (128 = full);
  the importer writes them halved and doubles them when it reads stock
  boards. The gloss (alpha) is the template's most common top-face alpha.
- **Re-applying.** The engine runs an importer only while its `ready` mark is
  missing; Apply removes it, and a failed import puts it back, keeping the
  last boards.
- **Shifted slots, tested.** Save with a custom board equipped, delete
  another design, apply, load: the board in the shifted slot is owned and not
  equipped, a stock board is equipped. Loading such a card without the
  plugin shows the stand-in board.
- The equip screen's turning board shows the equipped board only, so a
  custom board is seen there after equipping it (the game's behaviour).

Checked in the game (headless runs, Mac): a test board with an arrow to the
nose and text on both faces (orientation, mirroring, colours), a photo board
with script text for Moby and Mac, two boards at once, save and reload.

### Real board shape (2026-12-16)

The standard board model (`data/char/mdlps2.big|board_BoardFlexA.mpf`,
RefPack-packed; the high-detail mesh's top and base strips) is 193 × 45.5
model units and its texture coordinates are linear: 20.61 per unit along
(of 4096 for 128 texels), 32.76 per unit across (1536 for a 48-texel face;
top face in texture columns 48.7–95.3, base 0.7–49.5). A texel is so 1.6
times as long as it is wide. The editor therefore works in the board's real
proportions (1280 × 304 units per face) with the model's outline (its eight
stations per side, drawn as a smooth closed curve), and the export paints
the face squeezed into 128 × 48 texels, which the game stretches back. A
circle drawn in the editor came out round in the game (Mac, headless run).
Designs saved before (version 1, 1280 × 480) are upgraded on opening: their
layers keep their place across the board.

The rider chips mark who gets the board (✓) and who does not (+, dashed);
riders left out are named under the chips, and "All riders" adds them back.
The first real test failed because Mac had been switched off by a click
meant to choose him.

### Shapes, bindings and the 3D view (2026-12-16)

**Shapes.** A design has a shape: standard, skate, surf, cardboard or
snowskate (SSX3000 left out: many parts, no deck). The importer reads the
shape's models from the user's disc (`custom-boards/tools/models.py`): a model
file lists its levels of detail (u16 count at 4, header size at 8, per level
0x60 bytes: name, offset); each level is RefPack-packed VIF data, batches of
a header (`UNPACK V4-32`, strip count and lengths), texture coordinates
(`V4-16`, 1/32 texel), normals (`V3-16`) and positions (`V3-32`). Special
shapes keep the whole board in their "bindings" model (BoardFlexC/H/J/M are
stand-ins of one triangle). Instead of per-shape layouts the importer bakes:
each face texel of a deck triangle averages 4 × 4 points of the design
picture, found through the triangle's position (nose at the longer end,
across from one edge). Checked on the standard board against the earlier,
game-tested layout (same texture), then in the game for all four special
shapes (Mac, headless, separate cache): a numbered grid first showed every
special board drawn as a standard one: the new board's model rows were
appended at the end of the table, outside the rider's run of rows, which the
game indexes; inserted into the run, each board has its real shape and the
design reads the right way round. Special shapes appear under Boards →
Special, as the game's own do.

**Editor.** The face is 1280 units long and as wide as the shape is in
proportion; switching keeps the layers' place across. The outline of other
shapes is the model's top-face edge. Saving hands over the faces as 512-wide
pictures in those proportions (version 3 designs; older ones are upgraded
and saved again on opening).

**Bindings.** A colour for the standard board's bindings ("Original" keeps
the template's): the importer tints the bindings' texels keeping their
brightness (dark → black, mid → the colour, light → white), the 3D view does
the same in its shader. Checked in the game (blue).

**3D view.** WebGL 1 in the editor: the shape's triangles from the importer,
the faces at the texture's resolution on that model (`texels` in
`models.json`), the bindings with the shape's texture. It turns slowly
(Spin), can be dragged, and has Top/Base views. Without WebGL or before the
first apply the faces are shown flat. Checked in headless Chromium with the
importer's real data: both faces read the right way round from above and
below.

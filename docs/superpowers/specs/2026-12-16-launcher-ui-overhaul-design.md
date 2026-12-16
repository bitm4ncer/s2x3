# Launcher UI overhaul

Date: 2026-12-16. Status: implemented `[local]` (uncommitted), per the plan
`docs/superpowers/plans/2026-12-16-launcher-ui-overhaul.md`.

Implementation notes: the 3D board is read by a preview-only importer run
(`boards_preview`) when the Boards tab opens; dependency groups (a switch and
the settings it governs) start their own row in Settings; the F10 hint moved
from the footer into the Settings header; the footer shows "LT RT" hints for
Settings sections and the board's Top/Base.

Baseline: the current working tree, including the uncommitted board editor,
records and plugin work; nothing is committed as part of this work unless the
user asks (builder's call, following the user's "work locally").

## Why

The launcher grew feature by feature into one long page: a settings card with
eight sub-tabs on the left (one of them the board editor), and a "Rig" column
on the right that stacks engine, paths, save cards, records and the log. It
reads as crowded and chaotic:

- the board editor is a "session setting", which it is not;
- the same thing shows up in two places (the Xbox button pack and the menu
  plugin's pictures pack appear in the Textures tab *and* at their feature);
- every setting carries a sentence of help under it, so the screen is mostly
  grey text;
- the four pills under the header ("60 to 240 Hz", "Widescreen", "HD
  textures", "Plugins") look like buttons and do nothing.

The goal is a launcher that is clear at a glance, in the SSX 3 / Y2K look,
where someone who only wants to play gets there fast and someone who wants to
tune everything still finds it, in one obvious place.

## Goals

- Four main tabs, in this order: **Rig**, **Settings**, **Save games**,
  **Boards**.
- A global **Minimal / Advanced** switch that reduces what is shown.
- Every piece of information in exactly one place.
- Help text behind an info button, short and plain.
- No decoration that looks interactive.
- The board editor's 3D view visible at once, without a first apply, and a
  switch between editing on the flat faces and editing on the 3D board.
- Same look and feel throughout: deep navy, glacier blue, snow white, signal
  orange, angled panels, condensed lowercase display headings (Tomorrow),
  uppercase small labels.

## Non-goals

- No new front-end framework or build step (the UI stays plain HTML, CSS and
  JavaScript).
- No change to what the settings do, to the engine, or to the plugins'
  behaviour in the game.
- No new features beyond those named here (no custom radio, no new settings).
- No mobile or web layout.

## Anti-goals

- A second, separate "simple" UI that has to be kept in step with the full
  one.
- Hiding a setting in Minimal in a way that silently changes it: switching to
  Minimal only hides, values stay as they are.
- Losing gamepad or keyboard navigation.
- Breaking the first-run flow (no engine, no disc).

## Constraints (from `AGENTS.md`)

- Settings are data: the UI renders the engine's schema and must not
  hard-code fields. Minimal/Advanced therefore comes from the schema.
- Every user-visible action keeps a readable failure path.
- `cargo fmt`, warnings clean; `cargo test` and `cargo build` in the
  workspace and in `apps/desktop/src-tauri`.
- The browser mock in `main.js` (`call()` without Tauri) keeps working; it is
  how screenshots and UI tests are made without the game.

## Approaches

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | Rebuild the structure on the existing code: a new main navigation, the existing parts (settings renderer, save cards, records, board editor, texture panes) moved into the four tabs; schema gets a "basic" flag; help moves into popovers. | Keeps everything that works, moderate size, no new tooling. Needs care when moving parts so their event handlers keep working. |
| B | Rewrite the UI in Svelte or React. | Cleaner components, but about 9,000 lines anew, a new toolchain, and many chances to break things that work today. Out of proportion. |
| C | Restyle only (CSS). | Fastest, but leaves the structure, the duplicates and the wrong place of the board editor. Does not reach the goal. |

The user chose the direction (structure, Minimal/Advanced as "reduced
settings", layout A); A is the builder's call for how, stated to the user.

## Decisions

### Layout (user's choice: tabs at the top)

```
┌───────────────────────────────────────────────────────────────────────┐
│ s2X3  [rig] [settings] [save games] [boards]   ● Engine ready ● Disc ok │
│                                               ( Minimal | Advanced )   │
│ ┌───────────────────────────────────────────────────────────────────┐ │
│ │                      content of the main tab                      │ │
│ └───────────────────────────────────────────────────────────────────┘ │
│ ┌───────────────────────────────────────────────────────────────────┐ │
│ │ Ⓐ select · ✥ navigate · LB RB tabs   Save game: career     [play] │ │
│ └───────────────────────────────────────────────────────────────────┘ │
└───────────────────────────────────────────────────────────────────────┘
```

- Header: wordmark, the four main tabs as angled tabs (active one orange),
  engine and disc status as plain text with a coloured dot (not pills), the
  Minimal/Advanced switch.
- The tagline under the wordmark and the four decorative pills go.
- Content panel fills the space between header and dock and scrolls inside
  itself if needed (the window does not scroll as a whole).
- Dock: control hints, the active save card (name and record count; click
  opens Save games), the Play button with its existing "more ways to play"
  menu.
- Mockups: `.superpowers/brainstorm/1970736-1797381711/content/`
  (`navigation.html`, `rig-and-saves.html`, `boards.html`).

### Minimal / Advanced (user's choice: reduced settings)

- One switch in the header, stored in the launcher config (`ui.mode`,
  `"minimal"` or `"advanced"`). New installs start in Minimal. Builder's call:
  existing installs also start in Minimal; the switch is one click away.
- Tabs stay the same in both modes; each shows less in Minimal.
- Schema: `SettingsField` gets `basic: bool`. Minimal shows only fields with
  `basic`; Advanced shows all. When fields are hidden, a line at the end of
  the tab says "N more in Advanced" and switches the mode when clicked.
- Basic settings (builder's call, adjustable):
  - Display: Game rate, Fullscreen, Skip intro movies, Menu aspect.
  - Graphics: Internal resolution, Real-time lighting.
  - Controls: Trick spin controls, Button prompts (Xbox/PlayStation).
- Button prompts is a launcher setting (`ui.buttons`), not an engine one. It
  becomes an entry in a small launcher-side schema in the desktop app
  (same `SettingsField` shape, `group: "controls"`, `basic: true`), rendered
  by the same renderer and saved to the launcher config. Builder's call.
- Presets set all their fields, hidden or not: choosing a preset is an
  explicit action, and the tile says what it changes. "N more in Advanced"
  counts the hidden schema fields of the current sub-tab only. Builder's
  calls.
  - The engine's "advanced" group (renderer, sound, IOP) appears only in
    Advanced, as its own sub-tab.
- Non-schema panes (Tricky, Menu, Textures, Rig, Save games, Boards) mark
  their detail parts as advanced in markup (`data-advanced`); the same CSS
  rule hides them in Minimal. Examples: Tricky's per-part HUD switches and
  music modes, the Menu card's part switches, the Textures tab's pack list
  details, Rig's paths and log, the board editor's layer list details.

### Settings tab

- Presets (Original, Enhanced, Performance) as three tiles above the sub-tabs,
  visible in both modes.
- Sub-tabs: Display, Graphics, Controls, Tricky, Menu, Textures, and in
  Advanced also "Engine" (the former "advanced" group, renamed so it does not
  clash with the mode).
- Each field: label, an info button (i), the control. The help sentence moves
  into a popover that opens on click, on hover after a short delay, and on
  focus with the gamepad's Y button; Esc or B closes it.
- Graphics keeps its sections (Picture, Light, Snow & effects) and the
  "requires" indent and greying.
- `experimental` stays as a small tag next to the label.

### One place for everything

- Texture packs made by launcher features are shown only at their feature:
  `xbox-buttons` under Controls (Button prompts), `fresh-menu-graphics` in the
  Menu tab. The Textures tab lists disc textures, the HD upscale and the
  player's own packs. Mechanism (builder's call): a list of managed pack ids in
  `s2x3-core` (`textures::MANAGED_PACKS`) that the Textures pane filters out.
- The SSX Tricky disc moves to Rig; the Tricky tab keeps only its feature
  cards (Courses, Music, HUD) and says "needs the SSX Tricky disc (Rig)" when
  it is missing.

### Rig tab

Two columns. Left: what the player brings. Right: what s2X3 makes of it.

- SSX 3 disc (region, size, saves folder; Change disc).
- SSX Tricky disc (used by courses, music, HUD; Change disc).
- Engine (build, played time, update count, the three newest changes with
  "N more", Update engine, Previous build, build progress and cancel).
- Advanced only: Paths (engine, disc, saves; Change paths, Open saves folder)
  and Engine log (Previous session, Copy diagnostics).
- First run (no engine or no disc): the existing setup flow (drop zone,
  preflight, build) is shown in the Rig tab, and the app opens on Rig until
  setup is done. Afterwards it opens on the last used tab.

### Save games tab

- Left: memory cards (Import, Export, New), one active.
- Right: records of the selected card: filter All / SSX 3 / Tricky, grouped by
  game, medal counts at the top.
- Clicking a card selects it for the records view; "Activate" makes it the
  card the game uses (as today).

### Boards tab

- Three columns: board list (thumbnails, New board, "N of 20"), stage,
  inspector (name, shape, base colour, bindings, layers, riders, Apply to game
  with the in-game state).
- The 3D view is there from the first open: when `preview/models.json` is
  missing, the launcher runs the board importer in a preview-only mode (reads
  the shape models from the disc, writes only `preview/`, touches no game
  file; about 2 s). The importer is our own `custom-boards` plugin in
  `s2x3-pack` (linked into the engine's `plugins/`), not engine code, so the
  mode is added there: `S2X3_BOARDS_PREVIEW=1` makes `prepare.py` read the
  stock boards and models and write `preview/` into a separate folder
  (`preview` in the plugin cache, written atomically) without touching
  `overlay/`, `boards.txt`, `applied.json` or `ready`. The launcher runs the
  script directly with `python3`, the same way the menu plugin's tool is run,
  so it does not depend on `ssx3 plugins prepare`. Without a disc, or without
  the plugin installed, the editor still works with the flat view and says
  why there is no 3D.
- Editing mode switch at the top of the stage: **Flat** and **3D**.
  - Flat: the flat face editor as today, the 3D board above it following every
    change (mockup B).
  - 3D: the 3D board is the work surface (mockup A). Click picks the layer
    under the pointer (ray against the deck triangles, then the triangle's
    position on the board → design coordinates, the inverse of the bake
    mapping already in `models.py`/`boards.js`). Drag moves the layer in
    design space; handles for scale and rotate are drawn projected onto the
    board. While dragging, the board eases to face the camera (top or base,
    whichever is being edited). New pictures, stickers and text land where
    the board was clicked last, or in the middle. Rims are not editable.
  - The mode is remembered per user.
- Toolbar: Top/Base, Picture, Stickers, Text, undo/redo, in both modes.

### Copy

- One short sentence per help text, plain words, no engine jargon in Minimal
  fields. All existing help texts get this pass; schema help strings are
  shortened in `s2x3-engines`.
- Status lines under card titles go unless they say something the player
  needs to act on.

### Gamepad and keys

- LB/RB switch main tabs; LT/RT switch sub-tabs (Settings) or Top/Base
  (Boards). Builder's call, replacing LB/RB for sub-tabs today.
- The dock hints follow the active tab.

## Left to the builder

- Exact spacing, sizes and animation; the mockups give the direction.
- The order in which parts are moved (one main tab at a time is suggested, so
  the app keeps working between steps).
- The info popover's markup and positioning.
- Which non-schema details carry `data-advanced`, beyond the examples.
- Splitting `main.js` into modules if it helps (plain ES modules, no build
  step).

## Testing

- Mock mode: screenshots of every main tab and sub-tab in Minimal and
  Advanced, first-run state, and the board editor in both editing modes.
- Unit tests where logic moves to Rust (managed packs, `basic` flag, config
  mode, preview-only importer run).
- 3D picking: a test page that clicks known points of a known board and checks
  the design coordinates.
- Real window: launch, switch every tab, play a session, apply a board.

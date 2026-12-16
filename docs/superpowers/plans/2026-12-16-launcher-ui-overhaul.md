# Launcher UI Overhaul Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Restructure the s2X3 desktop launcher into four main tabs (Rig, Settings, Save games, Boards) with a Minimal/Advanced switch, help behind info buttons, no duplicates, and a board editor whose 3D view is there at once and can be edited directly.

**Architecture:** The existing plain HTML/CSS/JS front end is rebuilt in place: a new header and main-tab router (`shell.js`) host the existing parts (settings renderer, texture/Tricky/Menu panes, save cards, records, board editor), moved into four views. Pure logic that can be tested without a browser goes into `logic.js` (classic script that also exports for Node). Minimal/Advanced is data: a `basic` flag in the engine schema, a `ui.mode` in the launcher config, `data-advanced` on non-schema details.

**Tech Stack:** Rust 2021 (s2x3-core, s2x3-engines, Tauri 2 app), plain JavaScript/CSS/HTML (no build step), WebGL 1, Python 3 (custom-boards importer), Node's built-in test runner for `logic.js`.

**Spec:** `docs/superpowers/specs/2026-12-16-launcher-ui-overhaul-design.md` (read it with this plan). Mockups: `.superpowers/brainstorm/1970736-1797381711/content/{navigation,rig-and-saves,boards}.html`.

## Global Constraints

- Baseline is the current working tree (uncommitted board editor, records, plugins). **No commits, pushes or PRs** unless the user asks; each task ends with the checks instead of a commit.
- Settings are data: the UI renders the schema; no hard-coded engine fields in the renderer.
- Every user-visible action keeps a readable failure path (toast or inline message).
- `cargo fmt`, warnings clean (the pre-existing `controller_rect_is_a_photo` warning is not ours); `cargo test` and `cargo build` in the workspace and in `apps/desktop/src-tauri`; `cargo build --features custom-protocol` for the window build.
- The browser mock (`call()` without Tauri, `mockInvoke` in `main.js`) keeps working for every new command.
- Look: deep navy `#0b2c4b`, glacier blue `#2f8fd4`, snow white, signal orange `#ee6a11`; angled tabs/buttons; Tomorrow (display, lowercase) for headings, small uppercase Inter labels. Existing CSS variables in `style.css` are the source.
- Main tab order exactly: Rig, Settings, Save games, Boards. Settings sub-tabs exactly: Display, Graphics, Controls, Tricky, Menu, Textures, and (Advanced only) Engine.
- Minimal is the default for every install (`ui.mode = "minimal"`).
- Basic fields exactly: `SSX3_TICK_HZ`, `SSX3_FULLSCREEN`, `SSX3_SKIP_MOVIES`, `SSX3_MENU_ASPECT`, `SSX3_RENDER_SCALE`, `SSX3_SHADOWS`, `SSX3_STICK_TRICKS`, launcher `ui.buttons`.
- Managed packs (shown only at their feature): `xbox-buttons`, `fresh-menu-graphics`.
- No game data in the repo; the board preview is written only to the engine's plugin cache.

## Review Focus

1. **First run** (no engine, no disc): the app must open on Rig with the setup flow, the other tabs must say what is missing instead of breaking. Test in Task 5.
2. **Hidden setting with a non-default value**: in Minimal a hidden field keeps its value and the tab's "N more in Advanced" still counts it; switching modes never writes settings. Test in Task 1 (logic) and Task 6.
3. **Board preview without disc or plugin**: the Boards tab must stay usable with the flat editor and say why there is no 3D; a failed preview run must not touch applied boards. Test in Task 4 and Task 9.
4. **3D click off the board or on a rim**: no layer change, no jump; dragging off the board keeps the last valid point. Test in Task 1 (picking) and Task 10.
5. **State refresh every 15 s / game running**: the active main tab, sub-tab, scroll position and an open board must survive `render()`; Play must stay reachable from every tab. Test in Task 5.

---

### Task 1: Pure UI logic module

**Files:**
- Create: `apps/desktop/src/logic.js`
- Create: `apps/desktop/tests/logic.test.mjs`
- Modify: `apps/desktop/src/index.html` (load `logic.js` before `boards.js`)

**Interfaces:**
- Produces (globals in the browser, `module.exports` under Node):
  - `SETTINGS_TABS = ["display","graphics","controls","tricky","menu","textures","engine"]`
  - `MAIN_TABS = ["rig","settings","saves","boards"]`
  - `fieldTab(f) -> string` (schema `group` → sub-tab; `"advanced"` and unknown groups → `"engine"`)
  - `visibleFields(schema, mode, tab) -> Field[]` (Minimal: only `basic`)
  - `hiddenCount(schema, mode, tab) -> number`
  - `visibleSubTabs(mode) -> string[]` (Minimal drops `"engine"`)
  - `startTab(state, saved) -> string` (`"rig"` when `binary.state !== "ready"` or `disc.state !== "ready"`, else `saved` if valid, else `"settings"`)
  - `rayTriangle(o, d, p0, p1, p2) -> {t,u,v} | null` (Möller–Trumbore, `t > 0`)
  - `pickDesignPoint(deck, o, d) -> {a, b, face} | null` (nearest hit over deck triangles `[[x,y,z,a,b,face]×3]`, `face` 1 top / 2 base; rims (`face` 4) → `null`; `a,b` interpolated with the barycentrics)

- [ ] **Step 1: Write the failing tests** in `tests/logic.test.mjs` (`node:test`, `assert/strict`, load with `createRequire`):
  - `fieldTab({group:"advanced"}) === "engine"`, `fieldTab({group:"weird"}) === "engine"`, `fieldTab({group:"graphics"}) === "graphics"`.
  - With schema `[{key:"A",group:"display",basic:true},{key:"B",group:"display",basic:false},{key:"C",group:"graphics",basic:true}]`: `visibleFields(s,"minimal","display")` keys `["A"]`; `visibleFields(s,"advanced","display")` keys `["A","B"]`; `hiddenCount(s,"minimal","display") === 1`; `hiddenCount(s,"advanced","display") === 0`.
  - `visibleSubTabs("minimal")` has no `"engine"`, `visibleSubTabs("advanced")` ends with `"engine"`.
  - `startTab({binary:{state:"missing"},disc:{state:"ready"}},"boards") === "rig"`; ready state with `"boards"` → `"boards"`; ready with `"nonsense"` → `"settings"`.
  - `rayTriangle([0,0,5],[0,0,-1],[-1,-1,0],[1,-1,0],[0,1,0])` has `t === 5`; same ray shifted to `[3,3,5]` → `null`; a ray pointing away (`[0,0,1]`) → `null`.
  - `pickDesignPoint` on one top triangle `[[0,0,0,0,0,1],[2,0,0,1,0,1],[0,2,0,0,1,1]]` with ray from `[0.5,0.5,3]` down → `{a:0.25,b:0.25,face:1}` (within 1e-9); same triangle with face 4 → `null`; two stacked triangles at z 0 (face 2) and z 1 (face 1), ray from above → face 1.
- [ ] **Step 2: Run** `node --test apps/desktop/tests/` — Expected: FAIL (module missing).
- [ ] **Step 3: Implement `logic.js`** as a classic script ending with `if (typeof module !== "undefined") module.exports = {...}`.
- [ ] **Step 4: Run** `node --test apps/desktop/tests/` — Expected: all pass. `node --check apps/desktop/src/logic.js`.

### Task 2: Schema `basic` flag, launcher mode, managed packs (core)

**Files:**
- Modify: `crates/s2x3-core/src/lib.rs` (`SettingsField`, `Ui`, the test module at the end)
- Modify: `crates/s2x3-core/src/textures.rs` (constant + test)
- Modify: `crates/s2x3-engines/src/ps2.rs` (every `SettingsField` literal; help texts)

**Interfaces:**
- Produces: `SettingsField.basic: bool`; `Ui.mode: String` (serde default `"minimal"`, values `"minimal" | "advanced"`); `pub fn Ui::set_mode(&mut self, mode: &str) -> anyhow::Result<()>` (rejects other values); `pub const MANAGED_PACKS: [&str; 2] = ["xbox-buttons", MENU_PACK];` in `textures.rs`.

- [ ] **Step 1: Write failing tests**
  - core: `ui_mode_defaults_to_minimal` (deserialize `[ui]\nbuttons = "xbox"` → `mode == "minimal"`); `ui_mode_rejects_unknown` (`set_mode("expert")` is `Err`, `set_mode("advanced")` sets it).
  - core textures: `managed_packs_are_the_features_own` (`MANAGED_PACKS` contains `"xbox-buttons"` and `MENU_PACK`).
  - engines: `basic_fields_are_the_quick_start_set`: the keys of `settings_schema()` with `basic` equal exactly `["SSX3_TICK_HZ","SSX3_MENU_ASPECT","SSX3_FULLSCREEN","SSX3_SKIP_MOVIES","SSX3_RENDER_SCALE","SSX3_SHADOWS","SSX3_STICK_TRICKS"]` (schema order); `help_texts_are_one_short_sentence`: every `help` is ≤ 90 characters and has no `". "` inside.
- [ ] **Step 2: Run** `cargo test` in the workspace — Expected: compile errors / failures.
- [ ] **Step 3: Implement** the field (doc comment: "shown in the launcher's Minimal mode"), `Ui.mode` with `set_mode`, the constant, `basic: true` on the seven fields, `basic: false` elsewhere, and shorten every help text to one plain sentence (keep meaning; e.g. Menu aspect: "How the 4:3 menus fill a wide window. Dynamic also fills pause screens." becomes "How menus use a wide window; Dynamic fills pause screens too.").
- [ ] **Step 4: Run** `cargo fmt --all && cargo test && cargo build` — Expected: pass, no new warnings.

### Task 3: Desktop backend: mode, launcher fields, pack filter

**Files:**
- Modify: `apps/desktop/src-tauri/src/lib.rs` (`FieldDto`, `StateDto`, `fields()`, new commands, handler list, tests)
- Modify: `apps/desktop/src-tauri/src/textures.rs` (`TexturePackDto`, `pack_dtos`)
- Modify: `apps/desktop/src/main.js` (`mockInvoke`: new commands and fields)

**Interfaces:**
- Consumes: Task 2 (`basic`, `Ui.mode`, `MANAGED_PACKS`).
- Produces:
  - `FieldDto.basic: bool`, `FieldDto.scope: String` (`"engine"` | `"launcher"`).
  - `StateDto.ui_mode: String`; `StateDto.schema` now also holds the launcher fields after the engine's.
  - `fn launcher_fields(config: &Config) -> Vec<FieldDto>`: one field `{key:"ui.buttons", label:"Button prompts", help:"Which controller's buttons the game and launcher show.", kind:"choice", group:"controls", choices:["xbox","ps2"], choice_labels:["Xbox","PlayStation"], default:"xbox", basic:true, scope:"launcher"}`.
  - Command `set_ui_mode(mode: String) -> Result<StateDto, String>`.
  - `TexturePackDto.managed: bool` (`MANAGED_PACKS.contains(id)`).
  - Mock: `set_ui_mode`, `ui_mode: "minimal"` in the mock state, `basic` on mock fields matching Task 2, the launcher field, `managed` on mock packs.

- [ ] **Step 1: Failing tests** in `lib.rs` tests: `launcher_fields_hold_button_prompts` (one field, key `ui.buttons`, `scope == "launcher"`, `basic`); `set_ui_mode_round_trips` (via a temp config: set `"advanced"`, reload, `ui.mode == "advanced"`; `"x"` errors). In `textures.rs` tests: `managed_packs_are_marked` (a temp packs folder with `xbox-buttons` and `my-pack` → `managed` true/false).
- [ ] **Step 2: Run** `cd apps/desktop/src-tauri && cargo test` — Expected: fail.
- [ ] **Step 3: Implement**; register `set_ui_mode` after `set_buttons` in the handler list. Saving the launcher field goes through the existing `set_buttons` (front end, Task 6).
- [ ] **Step 4: Run** `cargo fmt && cargo test && cargo build --features custom-protocol` — Expected: pass.

### Task 4: Board preview without apply

**Files:**
- Modify: `~/Projects/ssx3/s2x3-pack/custom-boards/prepare/prepare.py`
- Create: `~/Projects/ssx3/s2x3-pack/custom-boards/tools/test_prepare.py`
- Modify: `apps/desktop/src-tauri/src/boards.rs` (function, command, tests); `apps/desktop/src-tauri/src/lib.rs` (handler list); `apps/desktop/src/main.js` (mock)
- Modify: `~/Projects/ssx3/s2x3-pack/custom-boards/README.md` (one paragraph)

**Interfaces:**
- Produces:
  - Python: `write_preview(iso: Path, db, folder: Path) -> tuple[dict, Shapes]` (the stock boards, `riders.json`, `shapes/`, `models.json`, as `prepare` writes them today; returns the archives and shapes for reuse); `prepare_preview(iso: Path, out: Path) -> None` (stages `preview/` in `out/preview-staging`, swaps only `out/preview`; never touches `overlay/`, `boards.txt`, `applied.json`, `ready`); `main()` calls it when `S2X3_BOARDS_PREVIEW == "1"`.
  - Rust: `pub fn preview(config: &Config) -> Result<serde_json::Value, String>` runs `python3 <plugin>/prepare/prepare.py` synchronously with `SSX3_BASE_DISC`, `SSX3_PLUGIN_OUT=<cache>/plugins/custom-boards`, `S2X3_BOARDS_PREVIEW=1`, then returns `models()`. Errors (readable): game running → "close the game first"; plugin not installed → "the custom-boards plugin is not installed"; no disc → "choose the SSX 3 disc in Rig to see boards in 3D"; script failed → its last stderr line. Command `boards_preview() -> Result<serde_json::Value, String>` (`#[tauri::command(async)]`).
  - Mock: `boards_preview` returns `window.__mockBoardModels ?? null`.

- [ ] **Step 1: Failing Python test** `test_preview_keeps_applied_boards`: build a fake `out` with `overlay/x`, `boards.txt`, `applied.json`, `ready`; monkeypatch `write_preview` to write `models.json`; run `prepare_preview`; assert the four are unchanged and `out/preview/models.json` exists. Second test `test_failed_preview_keeps_old_preview`: `write_preview` raises → old `preview/` still there, no `preview-staging` left.
- [ ] **Step 2: Run** `cd custom-boards/tools && python3 -m unittest test_prepare` — Expected: fail.
- [ ] **Step 3: Implement** by extracting the preview half of `prepare()` into `write_preview` (so `prepare` calls it too) and adding `prepare_preview`.
- [ ] **Step 4: Rust failing tests** `preview_needs_a_disc` (config with a missing iso → `Err` containing "SSX 3 disc") and `preview_needs_the_plugin`.
- [ ] **Step 5: Implement**, run `python3 -m unittest` (all plugin tests) and `cargo test` in `src-tauri` — Expected: pass. Real check: with no game running, `boards_preview` against the real disc writes `~/.cache/ssx3/plugins/custom-boards/preview/models.json` and leaves `applied.json` byte-identical (compare checksums before/after).

### Task 5: Shell: header, main tabs, views, dock, mode switch

**Files:**
- Create: `apps/desktop/src/shell.js`
- Modify: `apps/desktop/src/index.html` (header, `<nav class="main-tabs">`, four `<section class="view" data-view="rig|settings|saves|boards">`, dock; remove `.hero` pills and the tagline)
- Modify: `apps/desktop/src/main.js` (`render()` writes into the views; `selectTab` becomes `selectSubTab`; header status text)
- Modify: `apps/desktop/src/style.css` (header, `.main-tab`, `.view`, `.mode-switch`, `[data-advanced]` rule, dock pill)

**Interfaces:**
- Consumes: Task 1 (`MAIN_TABS`, `startTab`), Task 3 (`state.ui_mode`, `set_ui_mode`).
- Produces (globals): `activeMain` (string), `selectMain(id: string): void` (stores `localStorage.mainTab`, toggles `.view[hidden]`, calls the view's render), `uiMode(): "minimal"|"advanced"`, `setUiMode(mode): Promise<void>` (calls `set_ui_mode`, sets `document.body.dataset.mode`, re-renders), `renderShell(state): void` (status text with dot: "Engine ready/missing", "Disc ok/missing"; dock pill "Save game: <card> · N records", click → `selectMain("saves")`).
- CSS rule: `body[data-mode="minimal"] [data-advanced] { display: none !important; }`.

- [ ] **Step 1: Mock screenshot checklist** (the UI has no DOM test harness; the CDP driver `scratchpad/cdp/drive.mjs` with the mock is the test): steps that click each main tab and toggle the mode, screenshot each. Expected now: fails (no main tabs).
- [ ] **Step 2: Implement** the shell; move the existing DOM parts into views (settings card → settings view; rig `<dl>`, paths, log → rig view; saves + records → saves view; boards pane → boards view) keeping their ids so existing handlers keep working. The content panel scrolls inside itself; the window does not.
- [ ] **Step 3: Review-focus checks:** mock with `?setup` (forced setup) opens on Rig and other tabs show "Set up the engine and disc in Rig first." with a button to Rig; after a forced `render(state, true)` the active main tab, sub-tab and scroll position are unchanged; Play is visible in every tab.
- [ ] **Step 4: Run** `node --check` on all JS, `node --test apps/desktop/tests/`, screenshots of all four tabs in both modes. Expected: tabs switch, mode switch hides `[data-advanced]`, no console exceptions in the driver log.

### Task 6: Settings view

**Files:**
- Modify: `apps/desktop/src/main.js` (`render` settings branch, `field()`, `presetRow()` → `presetTiles()`, `promptSet()` removed in favour of the launcher field, tab list from `visibleSubTabs`)
- Create: `apps/desktop/src/popover.js` (info popover)
- Modify: `apps/desktop/src/style.css`

**Interfaces:**
- Consumes: Task 1 (`visibleFields`, `hiddenCount`, `visibleSubTabs`, `fieldTab`), Task 3 (`basic`, `scope`).
- Produces: `infoButton(text: string): HTMLButtonElement` (`popover.js`; opens on click, on hover after 400 ms, on focus + gamepad Y; closes on Esc, B, outside click; one open at a time; `aria-describedby`); `presetTiles(): HTMLElement` (three tiles above the sub-tabs, active preset marked when all its values match).

- [ ] **Step 1: Screenshot checklist** for: each sub-tab in Minimal and Advanced; an open info popover; "N more in Advanced" line (click switches mode); Engine sub-tab absent in Minimal.
- [ ] **Step 2: Implement:** `field()` shows label + `infoButton(f.help)` + control (no `<small>` help); `experimental` tag stays; launcher-scope fields save through `set_buttons` and render from `state.buttons`; the "N more in Advanced" line under the field list when `hiddenCount > 0`. Hidden fields are not rendered, so `collect()` must merge unrendered values from `state.settings` (Review Focus 2).
- [ ] **Step 3: Review-focus check (2):** in the mock set `SSX3_AO=fast`, switch to Minimal, change Fullscreen, save → the saved settings still contain `SSX3_AO=fast`.
- [ ] **Step 4: Run** the screenshots and `node --test`. Expected: as listed, no exceptions.

### Task 7: One place for everything (Textures, Tricky, Menu)

**Files:**
- Modify: `apps/desktop/src/main.js` (`texPacks`, `renderTricky`, Menu pane)
- Modify: `apps/desktop/src/style.css`

**Interfaces:**
- Consumes: Task 3 (`managed`), Task 5 (`data-advanced`).

- [ ] **Step 1: Screenshot checklist:** Textures lists no managed pack; Controls shows Button prompts (launcher field); Menu shows the pictures pack state; Tricky has no disc bar and, with the Tricky disc missing (mock `?notricky`), says "Needs the SSX Tricky disc. Choose it in Rig." with a button to Rig.
- [ ] **Step 2: Implement:** filter `managed` packs out of `texPacks`; remove the Tricky ISO bar from `renderTricky` (its picker moves to Rig, Task 8); mark detail parts `data-advanced`: Tricky's HUD part switches and music mode list, Menu's part switches, Textures' pack details (priority, conflicts, folder buttons).
- [ ] **Step 3: Run** screenshots in both modes. Expected: as listed.

### Task 8: Rig and Save games views

**Files:**
- Modify: `apps/desktop/src/index.html`, `apps/desktop/src/main.js` (rig fill in `render()`, `setTrickyIso`, `renderCards`, `renderRecords`), `apps/desktop/src/style.css`

**Interfaces:**
- Consumes: Task 5 (views), Task 7 (Tricky picker moved).
- Produces: `selectedCard` (string, defaults to the active card), `selectCard(name): void` (re-renders the records for that card; does not activate it).

- [ ] **Step 1: Screenshot checklist** matching `rig-and-saves.html`: Rig left column SSX 3 disc and SSX Tricky disc boxes with "Change disc…", right column Engine (update count, three newest changes and "N more", Update engine, Previous build, progress/cancel) and, Advanced only, Paths and Engine log. Save games: cards left (Import, Export, +), records right for the selected card with filter and medal counts.
- [ ] **Step 2: Implement** with the existing ids and handlers; first-run setup (drop zone, preflight, build) renders inside the Rig view.
- [ ] **Step 3: Run** screenshots incl. `?setup`. Expected: as listed; the setup flow still works in the mock (choose disc, build progress).

### Task 9: Boards view with instant 3D and mode switch

**Files:**
- Modify: `apps/desktop/src/boards.js` (`renderBoards`, `renderEditor`, `drawPreviews`, editing mode), `apps/desktop/src/style.css`

**Interfaces:**
- Consumes: Task 4 (`boards_preview`), Task 5 (boards view).
- Produces: `boards.editMode: "flat" | "3d"` (stored in `localStorage.boardsEditMode`, default `"flat"`); `ensurePreview(): Promise<void>` (when `boards.models` is null and no preview ran this session, calls `boards_preview` once, shows "Reading the board models from your disc…", on error keeps the flat editor and shows the error in the stage).

- [ ] **Step 1: Screenshot checklist** matching `boards.html`: three columns; Flat mode = 3D strip above the flat editor; 3D mode = large 3D stage with the flat view collapsed below; the switch (Flat | 3D) in the stage bar next to Top/Base.
- [ ] **Step 2: Implement**; remove the "after the first apply" notes.
- [ ] **Step 3: Review-focus check (3):** mock with `boards_preview` rejecting → flat editor works, message shown, Apply still possible.
- [ ] **Step 4: Run** screenshots and `node --test`. Expected: as listed.

### Task 10: Editing on the 3D board

**Files:**
- Modify: `apps/desktop/src/boards.js` (`view3d`: inverse projection, pointer handlers in 3D mode, handle overlay)
- Modify: `apps/desktop/tests/logic.test.mjs` only if new pure helpers are added to `logic.js`

**Interfaces:**
- Consumes: Task 1 (`pickDesignPoint`), Task 9 (`boards.editMode`), existing editor functions `hitTest`, `handleAt`, `changed`, layer model.
- Produces: `view3d.rayAt(clientX, clientY) -> {o, d}` (model-space ray from the current view/projection matrices); `view3d.designAt(clientX, clientY) -> {x, y, face} | null` (editor coordinates: `x = a * BOARD.W`, `y = b * BOARD.H`, face `"top"`/`"base"`).

- [ ] **Step 1: Test page** `scratchpad`-only CDP script: load a mock design with one text layer at a known position, set yaw/pitch to the Top view, click the projected centre of that layer → layer selected; drag by 100 px → layer `x` moved by the matching design distance (±2%); click outside the board → selection unchanged (Review Focus 4).
- [ ] **Step 2: Implement:** in 3D mode, pointerdown picks via `designAt` then the existing `hitTest`/`handleAt` in design space; drag maps through `designAt`, keeping the last valid point when the pointer leaves the board; while dragging, ease yaw/pitch to face the edited side (≤ 300 ms) and stop Spin; draw selection box and handles by projecting the layer's corners; new layers land at the last clicked design point, else the middle; editing switches Top/Base to the face clicked.
- [ ] **Step 3: Run** the test page and `node --test`. Expected: selection, drag and off-board cases as in Step 1.

### Task 11: Gamepad, keys, hints

**Files:**
- Modify: `apps/desktop/src/main.js` (`bindGamepad`, `hints()`)

**Interfaces:**
- Consumes: Task 5 (`selectMain`, `MAIN_TABS`), Task 6 (sub-tabs), Task 9 (Top/Base).

- [ ] **Step 1:** Map buttons 4/5 (LB/RB) → previous/next main tab; 6/7 (LT/RT, `pressed`) → previous/next sub-tab in Settings, Top/Base in Boards; 3 (Y) → open the focused field's info popover. Keyboard: Ctrl+1…4 main tabs.
- [ ] **Step 2:** `hints()` shows "LB RB tabs" always, "LT RT sections" in Settings, "LT RT top/base" in Boards.
- [ ] **Step 3: Run** a CDP check that dispatches the keyboard shortcuts and confirms `activeMain`. Expected: tabs follow.

### Task 12: Copy pass and final verification

**Files:**
- Modify: `apps/desktop/src/main.js`, `apps/desktop/src/boards.js`, `apps/desktop/src/index.html` (UI strings), `docs/superpowers/specs/2026-12-16-launcher-ui-overhaul-design.md` (status: implemented, notes), `ROADMAP.md` (one line)

- [ ] **Step 1:** Shorten every remaining help/status line to one plain sentence; drop status lines under card titles unless they ask for an action.
- [ ] **Step 2: Full checks:** `cargo fmt --all`, `cargo test`, `cargo build` (workspace); in `apps/desktop/src-tauri`: `cargo test`, `cargo build --features custom-protocol`; `node --check` all JS; `node --test apps/desktop/tests/`; plugin `python3 -m unittest`. Expected: all pass, no new warnings.
- [ ] **Step 3: Screenshots** of every main tab and sub-tab in both modes, first run, Boards in both edit modes; compare with the mockups.
- [ ] **Step 4: Real window** (only if `pgrep -x ssx3-custom` is empty; restart only the launcher this session started): switch every tab, open the Boards tab (3D appears without apply), play a session, apply a board, check the log for new errors.

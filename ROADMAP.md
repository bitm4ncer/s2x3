# s2X3 Roadmap

s2X3 is a launcher and installer for SSX 3 ports. The first engine is the
PlayStation 2 / Rust port (`ssx3-decomp`); the Xbox recomp can follow as a
second adapter.

Since December 2026 the engine ships its own launcher (`SSX3-Launcher`:
pick the ISO, build the latest release, play). s2X3 does not compete on that
job. Its place is everything after the first start: settings, saves, texture
packs, plugins and the Tricky crossover below.

Guiding rule: **the launcher never contains engine code and never ships game
data.** It detects, configures and starts engines.

## Phases

### Phase 0 - Foundations (done)

- Rust workspace: `s2x3-core` (contract), `s2x3-engines` (adapters),
  `s2x3-cli` (`s2x3`).
- `EngineAdapter` with capabilities, settings schema, detection and launch.
- `ps2-rust` adapter: disc serial check, settings file, memory card, env.
- Config at `~/.config/s2x3/config.toml`.

Acceptance: `s2x3 detect` sees the disc and the engine; `s2x3 launch`
starts a playable game at 60 fps.

### Phase 1 - Desktop launcher v0.1 (done 2026-11-25)

- Tauri app (`apps/desktop`) with a static web UI, packaged for Linux first.
- One screen: game status, settings generated from the adapter schema,
  play button, controller hints with Xbox glyphs.
- Settings are written to the engine file; the launcher stores defaults and
  never overwrites what the engine's own overlay (F10) saved.
- Save game export/import: copies the memory card to/from a file chosen in a
  native dialog, keeps a timestamped backup before importing.
- Engine log tail in the UI.

Acceptance: a fresh user can point at disc + engine, change a setting, press
Play and get into the game; the app never blocks on the engine.

### Phase 2 - Installer

- First-run wizard: choose disc image, verify serial `SLUS_207.72`, show size
  and region, choose save folder.
- Engine setup: clone/pin `ssx3-decomp`, run its setup (`cargo setup`) with
  `SSX3_ISO`, show progress, run the build, verify the binary.
- Disk-space and toolchain checks (Git, Rust, Python): done, shown in the
  engine card before the build.
- Desktop entry and icon (Linux), shortcut (Windows), app bundle (macOS).
  `s2x3-desktop --play` is the target for a "play directly" shortcut.
- Version pinning and an update check for the launcher and the engine: the
  engine check with changelog and previous-build swap is done; the launcher
  shows a note when a newer release exists (no in-app update yet).

Acceptance: from a clean machine with Rust installed, the wizard ends in a
playable game without a terminal.

### Phase 3 - Quality and controller UX

- Fix the depth-readback stalls (`depth of frame N: the readback never
  completed`) on Intel/Mesa; measure frame times, not just fps.
- Controller navigation in the launcher (d-pad, A/B, LB/RB): done.
- Xbox button prompts **in the game** via the engine's texture replacement
  (`textures/replace/<hash>.png`), shipped as an optional own-art pack.
- Crash/log capture, "copy diagnostics" button: done (exit code, last log
  lines, the previous session's log is kept).

Acceptance: stable frame pacing on the reference laptop; prompts match the
connected pad.

### Phase 4 - Web companion

- Static site: landing page, screenshots, docs, download.
- Optional companion page that loads a **locally built** `ssx3-web` package;
  no hosted build, no game code on the server.
- Shared UI components with the desktop app where practical.

Acceptance: the site explains the project and never distributes game data.

### Phase 5 - Content and community (later)

Each item is its own project with its own risks:

- **Custom maps / Tricky courses**: install and manage the engine's plugin
  packages; needs a Tricky disc and a plugin builder.
- **SSX Tricky crossover**: see the section below.
- **Board editor**: works `[local]`. The BOARDS tab designs both faces of a
  board (pictures, stickers, text in six bundled OFL fonts, solid or gradient
  background, a stock board to start from) in five shapes (standard,
  skateboard, surfboard, cardboard, snowskate) with a binding colour and a 3D
  view, and puts the boards into the game through the `custom-boards` plugin
  (`s2x3-pack`): new boards in Equip Gear for the chosen riders, owned and
  equippable, kept on the memory card. Follow-ups: higher-resolution boards
  through a texture pack (the game draws board textures at 128 × 128).
- **Launcher layout**: done `[local]`. Five main tabs (Setup, Settings,
  Tricky, Saves, Boards), a Minimal/Advanced switch, help behind info buttons, the
  board editable flat or on the 3D board.
- **Quick race** (planned, UI first): a front end in the launcher in the
  spirit of SSX Tricky's menus: pick a course (SSX 3 and Tricky, with
  pictures, figures and records), then a rider, and start straight into the
  race through the engine's event boot (`SSX3_EVENT`, `SSX3_RIDER`). Single
  races only, no career progress; the game's own menus stay for the career.
  Next step: design the screens (flow, controller use, look) before any code.
- **Global highscores**: service + client, opt-in, no game data.
- **Multiplayer**: see "Online play" below.

## SSX Tricky crossover

The goal: SSX 3's mountain, riders, tricks and physics, with as much of SSX
Tricky's character as the user's own Tricky disc can supply. Everything is
built on the user's machine from that disc (`SLUS_203.26`); no Tricky data
is in this repo, in a release or in a plugin repository.

Who does what: converting and loading Tricky content is engine and plugin
work (`ssx3-decomp`, `npiriou/ssx3-decomp-more`) and goes upstream. s2X3
downloads the plugin code, runs its importer, shows progress and switches
each part on and off.

| Step | Part | State (2026-12-15) |
| --- | --- | --- |
| T1 | **Courses** | Works: 19 events as "Peak Tricky". Sky fix merged in the plugin (npiriou #3), career fixes merged upstream (#209). Event and loading pictures: `[local]` (engine and plugin branches) |
| T2 | **Music** | Works `[local]` (`tricky-music`): Tricky's songs on its courses, with their intensity changes; optionally on every peak; in the in-game radio without buying. Switch in the Tricky tab |
| T3 | **Voices** (announcer, trick call-outs, rider lines) | Not started |
| T4 | **HUD** (Tricky's race and trick display) | Works `[local]` (`tricky-hud`): meter, TRICKY letters, trick pill, layout, Tricky's font in HUD and menus; three part switches in the Tricky tab |
| T5 | **Course records** | Works `[local]` (`tricky-records`): SSX 3 and Tricky courses, with rider and medal; "records" section beside the save cards |
| T6 | **Loading screen and course intro** | Course figures on the loading screen: done `[local]`. Course intro: postponed |

`[local]`: built and tested on this machine, in the local `tricky-pack` plugins
or a local engine branch; not published or merged.

Each step is a separate switch in the Tricky tab, so a user can have the
courses without the music, or the music on SSX 3's own peaks. Next: T3.

### T2 - Music

Works `[local]`: the `tricky-music` plugin in the local `tricky-pack`.

- Importer: reads both discs and adds Tricky's 19 course songs to SSX 3's
  second music archive and song list, with a table of which song belongs to
  which course. Tricky's control files (EA Pathfinder 3.1) are rewritten in
  SSX 3's version 4.
- Code: one hook on the music player. On a Tricky course the playlist's turn
  goes to that course's songs, and they change intensity as in Tricky (the
  melody that comes in with the meter).
- The songs are in the in-game radio with Tricky's artists and "SSX Tricky"
  as album, unlocked without buying, and can be ticked for the playlist like
  SSX 3's own.
- Launcher: a Music card in the Tricky tab with an on/off switch and a choice
  between "only on Tricky courses" and "on every peak".
- Open: not published; tested by the owner on a few courses, not on all.

### T3 - Voices

- The announcer and the trick call-outs first; rider lines only if SSX 3's
  riders stay, since Tricky's lines belong to Tricky's cast.
- Needs a table from SSX 3's speech events to Tricky's samples. Where Tricky
  has no line for an event, SSX 3's stays.
- Engine side: the same audio extension point as T2, plus the speech event
  list. Unknown: how many of SSX 3's speech events have a Tricky counterpart.
- Done when: a run on Peak Tricky has Tricky's announcer for start, tricks
  and finish, and no silent event.

### T4 - HUD

Works `[local]`: the `tricky-hud` plugin in the local `tricky-pack`.

- Meter: Tricky's pole of discs, the ball and the TRICKY letters in place of
  SSX 3's spring meter. SSX 3's nine Uber steps are shown with Tricky's six
  letters: the T yellow, orange, red for the first three, then one red letter
  a trick, the whole word blinking at Super Uber.
- Trick points on Tricky's yellow pill, coloured by what the trick is worth.
- Layout: speed in one line with the race time below it, the place in
  Tricky's yellow digits.
- Font: Tricky's slanted font in the HUD and in all menus, and the HUD's
  lettering ("GO!", "FINISH!", "TIME'S UP", ...) redrawn in it.
- Launcher: a HUD card in the Tricky tab with switches for meter, layout and
  font; with all three off the plugin is not loaded.
- Open: the points that rise from a landed trick, the size of the points on
  the pill, the progress pole, the two-player HUD; boost and Uber earned in
  play are seen by the owner, not in scripted runs.

### T5 - Course records

- The engine keeps the results of plugin events off the memory card (they
  would land in the template event's record table), so nothing remembers a
  run on a Tricky course.
- A code-only engine plugin (`tricky-records`, in the local `tricky-pack`)
  reads time, score and place when a player finishes a plugin event and
  writes them to a file beside the memory card in use. The card itself is
  not touched.
- It keeps SSX 3's own events the same way (`ssx3/<course>:<event>`): the
  game's records are on the memory card, but nothing outside the game reads
  them there. Only runs finished with the plugin loaded are listed.
- One line per event and rider: the record of a course is its best line,
  with the rider who set it. The medal is the best place reached (1 to 3).
- s2X3 loads the plugin whenever it is there, shows the records in a
  "records" section under the save cards (filter SSX 3 / Tricky, a search
  from seven courses, a course opens to its riders, medals counted), and
  takes the file along when a profile is renamed, duplicated, backed up,
  restored or exported. `[local]`: the plugin is not published; without it
  the section does not appear.
- Not yet: records in a card shared as a pasted hash, anything shown in the
  game itself, progression (unlocks), both players of a two-player race
  (both results go to player 1's rider), events started from the menu or the
  career seen in a scripted run.

### T6 - Loading screen and course intro

- Done `[local]`: the loading screen shows Tricky's own difficulty, vertical
  drop and course length for a Tricky course instead of the template's
  (`docs/upstream/2026-12-15-plugin-course-figures.md`).
- Postponed: Tricky's course intro before a race (the camera flying over the
  course while the announcer introduces it). It is not a video: Tricky builds
  it in the game from two parts.
  - Camera: one file per course (`DATA/CAMERA/*.CML`) with a small director
    system: scenes (`GariFlyThru` = `GariFly01`, `GariFly02`), paths, camera
    regions and shots named Location, Moment, Transition, Staging. The format
    is not documented anywhere found; the coordinates are not plain floats.
  - Announcer: `DATA/AUDIO/SPEECH.BIG`, folder `narr`, banks sorted by the
    same shots (`Location_01`, `Location_Moments_01`,
    `Transition_Location_01`, `Staging_Area_01`) plus `headers.big`;
    `DATA/CONFIG/NASCRIPT.INF` maps each course to its lines by number.
    Sample format not decoded yet.
  - `DATA/VIDEO/TRACKS.MPC` is a making-of documentary, not the intros.
- What it would take: reading the camera format (likely by analysing how
  Tricky's executable loads it), converting its paths with the same transform
  as the courses, an engine hook that drives the camera before the race and
  holds SSX 3's start sequence, and the announcer lines. Several days, with an
  open outcome on the camera format.
- A smaller first step if picked up: the announcer's course line alone, played
  over SSX 3's own event panel at the start of a Tricky race (part of T3).

## Online play

Not a launcher feature yet. The state upstream (issue #196, 2026-12-11):

- The PS2 game's online layer is ported. A setting `SSX3_ONLINE=<host:port>`
  that points the game at a lobby is a prototype and not in the main branch.
- `brad-richardson/ssx3-decomp-server` has a lobby (matchmaking, rooms,
  chat, challenges) and a UDP relay; experimental, no releases, no public
  server. Two machines have finished a race over a LAN with equal results.
- Open upstream: online races run at about 0.85x speed; lockstep or another
  model; cross-play with PCSX2; cheating.

For s2X3, once the client side is merged upstream:

- A server field in the settings (from the adapter's schema, like every
  other option) and a "Play online" start variant.
- Optional: start a local lobby server for a LAN game, as a job like the
  other tools.
- Plugin courses online need both players to have the same plugin data;
  nothing is planned for that upstream.

## Working with the engine

Engine bugs are fixed **upstream** in `ssx3-decomp`, never in this repo. See
`AGENTS.md` for the workflow and `docs/upstream/` for the notes per bug.

## Non-goals

- Emulation, BIOS handling, piracy: the user brings their own disc.
- Hosting builds that contain game code.
- Using EA trademarks in the project name or logo.

## Open work

Day-to-day open points live in `backlog.md`; engine bugs in `docs/upstream/`.

The former parked task "Menu and intro-video fill (4:3 → window)" is done:
merged upstream as PR #95 (`SSX3_ASPECT=cover`), see
`docs/upstream/2026-11-25-menu-fill.md`.

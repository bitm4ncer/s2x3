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
- **Board editor**: likely an engine-side feature; the launcher only manages
  packs and previews.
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

| Step | Part | State (2026-12-13) |
| --- | --- | --- |
| T1 | **Courses** | Works: 19 events as "Peak Tricky". Open: sky dome, event pictures (local engine branch) |
| T2 | **Music** | Not started |
| T3 | **Voices** (announcer, trick call-outs, rider lines) | Not started |
| T4 | **HUD** (Tricky's race and trick display) | Not started |
| later | **Rider models** | Postponed |

Order: T2 first, then T3, then T4. Each step is a separate switch in the
Tricky tab, so a user can have the courses without the music, or the music
on SSX 3's own peaks.

### T2 - Music

- Importer: read Tricky's music from the disc and write it in the form
  SSX 3's music player loads, into the plugin's overlay.
- Engine side: the plugin plan names "audio banks" as a future typed
  extension point; it does not exist yet. To find out first: how SSX 3 picks
  and mixes its tracks (the radio, the per-section mix, the fade when the
  rider is in the air) and whether a replaced track survives that.
- Launcher: a "Tricky music" switch; a choice between "replace SSX 3's music"
  and "only on Peak Tricky" if the engine can tell them apart.
- Done when: a Tricky event plays Tricky's music from start to finish with no
  gap or wrong loop, and switching it off restores SSX 3's music.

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

- Tricky's race and trick display (the TRICKY meter, the trick names, the
  boost bar) in place of SSX 3's, at least on Peak Tricky.
- This is the largest of the three. The textures can come from the disc
  through the texture replacement s2X3 already manages; the layout and the
  meter's behaviour are code, so it needs hooks in the HUD functions or a
  native HUD extension point.
- First step: a note in `docs/upstream/` on which HUD functions are ported
  and hookable, before promising anything.
- Done when: a race on Peak Tricky shows Tricky's meter and it fills and
  empties by SSX 3's rules.

### Later - Rider models

Tricky's riders as playable characters. Postponed: a model needs a converter
and, above all, a mapping onto SSX 3's skeleton, or no animation and no trick
fits; then character select, outfits and voices. Not before T2 to T4 are in
use.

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

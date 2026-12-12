# Backlog

Open points, newest context first. Update or strike items when they land.

## Textures / Xbox buttons / HD upscale (state: 2026-12-12)

The pipeline: ISO → offline extract (`ssx3 dump-textures`, all SSH sheets) →
cumulative runtime dump on every launch → scan-based pack patch (face slots,
shoulder boxes, controller drawing) → `active/` merge → `SSX3_TEX_REPLACE`.
Handoff with the full picture: `docs/handoff/2026-11-27-textures.md`.

- [ ] **Re-read textures: one failure was never explained.**
      Reproduce: click → toast text → manually run
      `%APPDATA%\s2x3\engine\target\game\ssx3.exe dump-textures --iso <iso>
      --out %APPDATA%\s2x3\textures\dump` and compare. The tool itself exits 0
      (5714 written / 428 skipped entries are warnings).
- [ ] **HD upscale end-to-end run on the user's machine.**
      The toolchain exists (`textures/.tools/realesrgan/`), the launcher skips
      `--setup` when the exe is present, stdout streams into the status card.
      Verify a real run finishes and the pack merges; check the card shows
      progress instead of a fading toast. The batched upscaler
      (`--batch`/`--chunk`) landed on the engine side and the launcher uses it
      when available (commit `6a56388`) — confirm it actually engages.
- [ ] **Icon aesthetics of the Textures tab.**
      Current: 34 px orange badges, pill switch, folder/bin icons, no card
      left-border. The user called earlier iterations "kompletter Müll";
      a deliberate design pass (spacing, badge size, glyph weight, hover
      states) is still owed.
- [ ] **Remaining PS2 art in sheets the scan does not match.**
      The patch only touches 256×256 sheets whose face slots exactly equal
      `assets/glyphs/ps2-slot{1..4}.png`. Any sheet with a different slot
      layout (or a third controller clone, e.g. on a loading screen) is
      missed. Find them by exact-sprite `bytes.find` scans over the dump.
- [ ] **Runtime-only atlas coverage.**
      Pause (`75df…`) and LUI-screen art only enter the dump during a game
      session (launch passes `SSX3_TEX_DUMP`). After a session the next
      start patches + merges. Acceptable v1; a LUI file-format reader would
      make it fully offline.
- [ ] **`.patched` marker compares dump file COUNT.**
      Renaming same-count dumps will not retrigger a pack regeneration
      (`texreplace::complete`). Fine for now; a content hash would be exact.
- [ ] **`textures_dump_stale` hashes the whole ISO.**
      Never call it from a render path (it stalled the main thread and
      overflowed the stack once). The UI uses a localStorage flag instead.

## Upstream engine work (workstream B)

- [ ] **PR for `s2x3/dump-textures`** (offline extractor + `SSX3_STICK_TRICKS`
      + `pr/hud-edge` merge). The branch lives in the engine checkout at
      `s2x3/dump-textures` (head `492c1b9` at handoff time); nothing pushed.
      The shared worktree has since moved to `s2x3/event-pictures`, so check
      `git log` before reusing it. Note: `docs/upstream/2026-11-26-dump-textures.md`
      has the PR body draft. Do not push shared branches without asking.
- [ ] **`tools/upscale-textures.py` `--batch` change is uncommitted** in the
      engine worktree (belongs to whoever wrote the batched upscaler —
      decide the branch and commit it there, not in this repo).
- [ ] **428 SSH entries skip decoding** (mip-chain / unusual chunk layouts,
      counted as warnings). Round out `file_tex` when they matter for
      upscaling coverage.

## Housekeeping

- [ ] Engine worktree `.cache/diagnostics/*.log` and `plugins/` are untracked
      local artifacts; ignore or clean.

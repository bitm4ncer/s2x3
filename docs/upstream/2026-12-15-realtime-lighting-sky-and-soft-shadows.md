# Real-time lighting: shadows on the sky, hard edges, plugin worlds

Status: `[local]` — three changes in the engine checkout
(`~/Projects/ssx3/ssx3-decomp`, branch `s2x3/local-play`, uncommitted), no PR.
Engine base: `origin/main` 13 commits behind upstream at the time of writing.

## Symptoms

With `SSX3_SHADOWS=1` (the experimental real-time lighting):

1. The course's shadows fall on the sky and on the far backdrop mountains.
   Seen on Peak 2's evening courses; repro `SSX3_EVENT=CBA2 SSX3_SHADOWS=1`,
   frame 500: a hard shadow shape lies across the backdrop mountain.
2. The shadow edges are hard (a fixed 3x3 filter), with no setting for it.
4. Shadows turn and jump as the rider moves. Repro `SSX3_EVENT=ARA1
   SSX3_SHADOWS=1`: around frame 640..700 the shadows swing by about 15
   degrees within 40 frames, and at frame 684 a large shadow in front of the
   camera vanishes.
3. On a plugin's world (the Tricky courses) the terrain turns dark: such a
   world has its own baked lighting and nothing the renderer's lighting is
   fitted to.

## Cause

1. `crates/ssx3-gfx/src/lib.rs` gives the receive flag (4096) to every
   `Mat3Mesh`, `Mat6Skin` and `Bezier` draw on the main target. The sky and
   the backdrop are `Mat3Mesh` draws without depth writes; they stand inside
   the widest cascade, so the casters shade them.
2. `sun_lit` in `crates/ssx3-gfx/src/gpuvu.wgsl` takes four filtered taps
   half a texel apart.
3. Nothing tells the renderer that the world is a plugin's.
4. Two causes. The shadows' direction is the frame's key light, taken from
   the lit meshes on screen (`gs.rs`), eased over about ten frames: the game
   gives one on few frames, and it differs by place
   (`SSX3_SHADOW_DEBUG=print`: `[0, 0.6, 0.8]`, then `[-0.21, 0.43, 0.88]`).
   And the casters are those of the active sections only
   (`world_casters.rs`): the game drops the sections behind the rider, and
   their casters' shadows, which still reach the ground in view, go with
   them (`SSX3_CASTERS_DEBUG=1`: 12 casters removed at that frame).

## Local changes

1. `lib.rs`: a `Mat3Mesh` draw without depth writes does not receive
   (`SSX3_SHADOW_DEBUG=sky-recv` brings the old behaviour back).
2. `gpuvu.wgsl`, `shadow.rs`: `SSX3_SHADOW_SOFT=<world units>` (0..200,
   default 0 = as before): 4x4 filtered taps over that radius, the same width
   on the ground in every cascade (capped at 16 texels). The value travels in
   the unused `sh.p.y`.
3. `ssx3-render/src/world_casters.rs`, `ssx3-game/src/event_boot.rs`,
   `ssx3-gfx/src/lib.rs`: `event_boot::set_world` tells the renderer whether
   a plugin world is set; the frame's light is then `None`, i.e. the game's
   own lighting.

4. `ssx3-gfx/src/lib.rs`: the shadows are cast along the key light summed
   over the stay in a world (starting from the light before, at twenty
   frames' weight) instead of the eased frame value
   (`SSX3_SHADOW_DEBUG=live-sun` brings that back).
   `ssx3-render/src/world_casters.rs`: casters that leave the set stay, as
   they were, until their address is used again, the course changes or more
   than 240,000 vertices of them are kept (oldest go first);
   `SSX3_CASTERS=shown` keeps none.

5. `ssx3-gfx/src/lib.rs`, replacing the direction of change 4 wherever the
   course has a sun: the shadows are cast along the world painter's sun,
   lifted to at least 20 degrees, and along the summed key light (lifted
   likewise) only where there is none. On `CBA2` (Launch Time) the key light
   sinks to the horizon (`[0.02, -1.0, 0.0]`), so the old choice went from
   the key light to the painter's sun mid-run (around frame 600..700 the
   whole course's lighting changed); the two differ by 60 to 80 degrees of
   azimuth on `ARA1` and `CBA2`. The per-course lighting fits were made
   under the key light and are not redone. `SSX3_SHADOW_DEBUG=live-sun`:
   the choice as it was.

6. `ssx3-gfx/src/gpuvu.wgsl` `terrain_light` and `shadow.rs`: new
   `SSX3_TERRAIN_FLAT=0..1` (in `sh.shade.w`): the sun's N·L and the sky
   fill on the terrain follow level ground that far instead of each face.
   The terrain's faces meet at creases the baked light hid; with the bake
   layer off every crease showed as a step in brightness (Launch Time).
   Default 0 (unchanged). Sharing the normals across patches
   (`bezier::gpu::with_normals`) was tried first and changed nothing
   visible; the steps are in the geometry, not at the patch seams.

7. Tried and removed again: soft spray (`SSX3_SOFT_SPRAY`, the snow spray
   faded before the surface behind it via the depth snapshot). The spray
   sits so close to the snow and the riders that it mostly thinned the
   cloud; side by side the difference was not visible. The hard-edged
   sheet beside the rider on Snow Jam that prompted it is terrain, not
   spray. Note for a retry: the particles are drawn through the unlit
   shortcut of `gpu_fragment` (`LIT == 0`) without real-time lighting.

## Checked

Headless, 1280x720, plugins off: `CBA2` frame 500 before and after (the
shadow on the backdrop mountain is gone; rider, rails and terrain still cast
and receive); `SSX3_SHADOW_SOFT` 3, 8 and 20. `tricky/mesablanca` with
`SSX3_SHADOWS=1` against `0`: the same picture but for particles.

`ARA1` frames 500..1300 every 4 frames, before and after change 4: the
shadow that vanished at frame 684 stays; the direction moves from
`[0, 0.6, 0.8]` to `[-0.03, 0.56, 0.83]` over the ride (sampled every 60
frames; the largest move between two samples is about 8 degrees, where the
game's first key lights arrive).

Not checked: the cost of the kept casters, courses with a changing sun, a
real play session and its frame rate (16 taps instead of 4),
other courses' backdrops, whether any real scenery is a mesh without depth
writes and now stays unshaded, a plugin world followed by a native event in
one session.

## Launcher

`SSX3_SHADOW_SOFT` is the "Shadow edges" setting (Sharp / Soft / Very soft,
default Soft). An engine without the change ignores it and draws sharp
edges; nothing else in the launcher depends on these changes.

**2026-12-16: taken out of the launcher.** In play the feature did not make the
courses look better: the snow tiles show in different shades (the terrain's
lighting differs from tile to tile), shadows still pop now and then, and the
picture gets busier. The launcher no longer offers real-time lighting or its
three sub-settings and removes `SSX3_SHADOWS`, `SSX3_SHADOW_STRENGTH`,
`SSX3_SHADOW_SOFT` and `SSX3_TERRAIN_FLAT` from the settings file it writes
(`RETIRED_KEYS` in `crates/s2x3-engines/src/ps2.rs`). The engine keeps the
option in its F10 overlay; the local engine changes above stay unsubmitted.

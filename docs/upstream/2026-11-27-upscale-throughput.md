# HD upscale is process-start bound, not GPU bound

Date: 2026-11-27
Engine checkout: `C:\Users\konta\Projects\ssx3\sdump`
Tool: `tools/upscale-textures.py`
Launcher: `apps/desktop` (`textures_upscale`)

## Symptoms

- "HD upscale" on an RTX 4070 runs at roughly one texture every 4–5 seconds.
  The full dump (22,348 files, 6,719 at or above the 32 px minimum) would take
  eight hours or more.
- A 30-texture benchmark with `--jobs 2` produced only 10 outputs before the
  tool exited; the launcher then has no pack to show.

## Measurements

All on the same 30 dumped 256×256 textures, Real-ESRGAN ncnn Vulkan
20220424, models from the launcher's `.tools/realesrgan/models`:

| Path | Wall time | Per texture |
|---|---|---|
| Tool, `--jobs 2` (per-image processes) | 133.9 s (10 outputs) | 4.46 s |
| Tool, `--jobs 8` | crashed (`0xc0000005`) | — |
| `realesrgan-ncnn-vulkan` on one image, `-v` | 8.51 s | 8.51 s |
| `realesrgan-ncnn-vulkan` on a 30-image directory, one process | 13.48 s | 0.45 s |

The one-image run reports both adapters and uses the RTX 4070:

```
[0 NVIDIA GeForce RTX 4070] ...
[1 Intel(R) UHD Graphics 770] ...
```

## Cause

`upscale()` spawns a new `realesrgan-ncnn-vulkan` process per texture — one
for the padded colour, one for the raw colour and one for alpha when the
texture is not opaque. Every process reloads the model and initialises the
Vulkan pipelines again. On this machine that fixed cost is about 8.5 s, while
the actual 256×256 ×4 inference is a fraction of a second. The tool's
`--jobs` only runs more of those short-lived processes at once; `--jobs 8`
also exhausts whatever the driver/VRAM tolerates and crashes.

## Proposed fix (engine tool)

Add a chunked `--batch` mode:

1. Prepare the padded colour, raw colour and alpha inputs for N textures
   into per-model directories (`auto` splits cut-outs to x4plus and the rest
   to ultrasharp).
2. Run `realesrgan-ncnn-vulkan` once per model over that directory, so the
   model and pipelines are created once per chunk.
3. Read the outputs back, apply the same binary-alpha curve / raw composite /
   crop as today, and write the pack images.
4. Fall back to the existing per-image path for any texture whose batch
   output is missing, and keep `--jobs` for that path.

Suggested chunk size 256: one chunk is about 128 MB of padded inputs and
1 GB of upscaled outputs, and the 6,719 eligible textures need 27 chunks.

## Batch prototype

Implemented in the engine worktree on `s2x3/upscale-batch`
(`tools/upscale-textures.py`, `--batch --chunk N`), PR
<https://github.com/andersfischernielsen/ssx3-decomp/pull/108>. The same
file is copied into the local `sdump/tools/` checkout (uncommitted) so the
launcher can use the batch path before the PR is merged. The launcher probes
`--help` and falls back to the per-image call when the tool is older, so an
engine without PR #108 keeps working.

Measured on the same machine and dump:

- 8 textures: old path 59.3 s → batch 16.0 s, outputs pixel-identical
  (0 differing pixels in all 8 RGBA images).
- 30 textures: old path 133.9 s (and aborted after 10 outputs) → batch
  52.1 s with all 30 outputs.
- 256 textures in one chunk: 189.6 s, 256 outputs. Extrapolated for the
  6,719 eligible textures: about 83 minutes of batch time plus assembly.
- The cut-out alpha is kept out of the Real-ESRGAN batch and resized
  bicubic exactly like the per-image path, so binary-alpha textures stay
  identical too.

Expected time is roughly 1.5–2 hours instead of eight, dominated by the
remaining per-texture PNG/alpha work rather than GPU startup.

## Launcher side

The launcher should probe the tool for `--batch` support and use it when
present; otherwise it keeps the current invocation. This keeps the launcher
compatible with engines that have not picked up the tool change yet.

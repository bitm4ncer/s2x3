<p align="center">
  <a href="https://bitm4ncer.github.io/s2x3/">
    <img src="docs/assets/icon.png" alt="s2X3" width="120">
  </a>
</p>

<h1 align="center">s2X3</h1>

<p align="center">
  <strong>A clean launcher and installer for the native SSX 3 port on PlayStation 2.</strong><br>
  Your disc, your settings, one place.
</p>

<p align="center">
  <a href="LICENSE"><img alt="License: GPL-3.0-or-later" src="https://img.shields.io/badge/license-GPL--3.0--or--later-blue"></a>
  <a href="https://github.com/bitm4ncer/s2x3/releases/latest"><img alt="Linux alpha" src="https://img.shields.io/badge/Linux-alpha-f26a1b?logo=linux&amp;logoColor=white"></a>
  <a href="https://github.com/bitm4ncer/s2x3/releases/latest"><img alt="Windows alpha" src="https://img.shields.io/badge/Windows-alpha-f26a1b?logo=windows&amp;logoColor=white"></a>
  <a href="https://github.com/bitm4ncer/s2x3/releases/latest"><img alt="macOS planned" src="https://img.shields.io/badge/macOS-planned-555555?logo=apple&amp;logoColor=white"></a>
  <a href="https://github.com/bitm4ncer/s2x3/releases/latest"><img alt="Status: alpha" src="https://img.shields.io/badge/status-alpha-f26a1b"></a>
  <a href="https://github.com/andersfischernielsen/ssx3-decomp"><img alt="Engine: ssx3-decomp" src="https://img.shields.io/badge/engine-ssx3--decomp-123a63?logo=rust&amp;logoColor=white"></a>
</p>

> **You need your own SSX 3 PS2 USA ISO.** s2X3 ships no game data and no ISO.
> Use a legally owned copy of the game. [Search DuckDuckGo](https://duckduckgo.com/?q=SSX+3+USA+PS2+ISO)
> for the USA disc image (`SLUS_207.72`).

---

s2X3 is a desktop launcher for [ssx3-decomp](https://github.com/andersfischernielsen/ssx3-decomp),
the native Rust port of SSX 3 for PlayStation 2. It detects your installation,
edits the engine settings through a schema, starts the engine as a child
process and keeps paths, saves, textures and logs in one place.

It is not an emulator, not a recompiler and not a game distribution. It ships
no engine code and no game data. You bring your own USA disc image.

![s2X3 launcher](docs/assets/launcher.png)

[**Website and screenshots →**](https://bitm4ncer.github.io/s2x3/)

## Features

### Play

- **Disc detection**: finds the USA disc image (`SLUS_207.72`), reads its boot serial and size, and blocks Play until engine and disc are ready.
- **One click play**: starts the native port as a child process; the launcher stays responsive and shows the engine log.
- **First run**: drop the ISO into the window, then **download & install** clones `ssx3-decomp`, runs its setup and builds it, with the build log in the app.
- **Engine update**: the rig shows the engine commit and how far it is behind the engine repository. **Update** fast-forwards, sets up and rebuilds, and reports a failure with the last log line.

### Settings

Every option is generated from the engine adapter's schema, written to the
engine's own config file and merged with changes made in the in-game overlay
(F10). Nothing is hard-coded in the UI.

| Tab | Options |
| --- | --- |
| **Display** | Updates per second (60 to 240 Hz), aspect (follow the window, 4:3, 16:9, stretch, cover), fullscreen, skip intro movies, host clock, race HUD at the screen edges |
| **Graphics** | Internal resolution, render size, render resolution, field of view, anisotropic filtering, texture sharpness, anti-aliasing, ambient occlusion, bloom, real-time lighting, snow sparkle |
| **Controls** | Button prompts (PlayStation 2 or Xbox), second controller, trick spin controls (cross pad, left stick or right stick) |
| **Textures** | Texture packs, Xbox button patch, HD upscale (see below) |
| **Tricky** | SSX Tricky courses as a plugin (see below) |
| **Advanced** | Keep speed when slow, fast math, renderer, sound, pads and memory card, game files |

### Saves

- **Memory card profiles**: create, duplicate, rename, delete and switch between cards; the active one is passed to the engine.
- **Export and import**: a card as a file, or as a short text hash to copy and paste to another player.
- **Backups**: importing a save file over the memory card keeps a timestamped copy of the old one.

### Textures

- **Offline extraction**: reads every texture sheet from your disc into a local dump without starting the game; each game session adds the textures only seen at runtime.
- **Texture packs**: import a pack from a zip or a folder, switch packs on and off, remove them. Enabled packs are merged into one active set for the engine.
- **Xbox prompts in the game**: with Xbox prompts selected, the launcher patches the sheets that carry the PlayStation face buttons, shoulder buttons and controller drawing, as a generated pack.
- **HD upscale**: upscales the dump into an HD pack with Real-ESRGAN (needs a Vulkan GPU), with streamed progress and retry.

### SSX Tricky courses

- Downloads the Tricky plugin code ([npiriou/ssx3-decomp-more](https://github.com/npiriou/ssx3-decomp-more), pinned), never game data.
- Takes your own **SSX Tricky (USA)** disc image (`SLUS_203.26`), checks the serial and that the image is complete.
- **Prepare** imports the 19 course events from that disc; **Build** compiles the engine with the plugin's front end. Both show a progress bar.
- A switch turns the courses on and off without removing them.

### Command line

`s2x3` is the reference client; the desktop app uses the same core.

| Command | Purpose |
| --- | --- |
| `s2x3 init` | Write the launcher config |
| `s2x3 detect` | What is installed and where |
| `s2x3 doctor` | Paths, versions and hints for a bug report |
| `s2x3 settings` | List, set or remove engine settings |
| `s2x3 saves` | Inspect, export or import the save file |
| `s2x3 textures` | List, import, enable, disable, remove, extract, upscale |
| `s2x3 install` | Build the engine from its sources |
| `s2x3 launch` | Start the engine |

## Requirements

### Systems

| System | Launcher | Engine |
| --- | --- | --- |
| **Windows 10/11 (64-bit)** | Alpha installer; WebView2 is installed by the bootstrapper. | DirectX 12 or Vulkan, with the current NVIDIA/AMD/Intel driver. |
| **Linux x86_64** | Alpha AppImage, `.deb` or `.rpm`; WebKitGTK 4.1 is required. | Vulkan through Mesa (RADV/ANV) or the proprietary NVIDIA driver. |
| **macOS** | Planned. | Metal (the engine builds; the launcher does not ship yet). |

### GPUs

The renderer is `wgpu`; it uses **DirectX 12 on Windows** or **Vulkan 1.1+ on Linux** (Vulkan is also available on Windows). The common families below run with current drivers. This is a compatibility list, not a fixed performance promise: the project is tested on Intel Iris Xe, which reaches 60 fps with the heavy effects off.

| Vendor | Windows | Linux |
| --- | --- | --- |
| **NVIDIA** | GeForce GTX 750 Ti, GTX 900 / 10 / 16 series, RTX 20 / 30 / 40 / 50 series; equivalent Quadro | The same GPUs with the current proprietary NVIDIA driver (535 or newer). |
| **AMD** | Radeon RX 400 / 500 / 5000 / 6000 / 7000 / 9000 series, Vega, and Ryzen APUs with Radeon graphics | Mesa RADV/AMDVLK or the AMD proprietary driver; the same families. |
| **Intel** | Iris Xe, Arc A/B, UHD 620 / 630 / 770; older HD 530/630 may work but are not recommended | Mesa ANV; the same families. |

- Install the current GPU driver; the Microsoft Basic Display Adapter has no Vulkan/DX12.
- Linux needs the Vulkan loader and a current Mesa or NVIDIA driver. X11 and Wayland are supported.
- WSL is not supported for the engine.
- Integrated GPUs and older cards may need the heavy graphics effects off to hold 60 fps.

### Other requirements

- Your own **USA** disc image of SSX 3 for PlayStation 2 (`SLUS_207.72`). No game data is included.
- **Rust (stable)** to build the engine from source; about **7 GB** free disk. **Python 3** is needed for the Tricky course import and the HD upscale tool, and for engines older than upstream PR #150.
- Linux build packages: `pkg-config`, `libasound2-dev`, `libudev-dev`, plus WebKitGTK 4.1 for the launcher.
- Windows build: the MSVC toolchain (not WSL).
- Linux is the daily-driver. Windows and Linux alpha installers are published in [Releases](https://github.com/bitm4ncer/s2x3/releases/latest); macOS is planned.

## Install

Alpha installers for Windows and Linux are in
[Releases](https://github.com/bitm4ncer/s2x3/releases/latest). The current
release is **v0.0.1** (2026-11-25); texture packs, memory card profiles, the
Tricky tab and the engine update button came later and are only in a build
from source.

## Build from source

The CLI:

```sh
git clone https://github.com/bitm4ncer/s2x3.git
cd s2x3
cargo build --release
./target/release/s2x3 detect
```

The desktop app (the web UI is embedded at build time, so rebuild after
editing `apps/desktop/src`):

```sh
cd apps/desktop
npm install
npm run tauri dev
```

The app can download and build the engine for you. To do it by hand:

```sh
git clone https://github.com/andersfischernielsen/ssx3-decomp.git ~/Projects/ssx3/ssx3-decomp
cd ~/Projects/ssx3/ssx3-decomp
SSX3_ISO="/path/to/SSX 3 (USA).iso" cargo setup
cargo build --profile game -p ssx3
```

Point s2X3 at the engine folder and the ISO in **Change paths**, then press
**play**.

## Repository layout

```
crates/s2x3-core/      models, config, texture packs, EngineAdapter
crates/s2x3-engines/   one module per engine (ps2.rs today)
crates/s2x3-cli/       the s2x3 command line
apps/desktop/          Tauri app: src/ (UI), src-tauri/ (commands)
site/                  the website (GitHub Pages)
docs/                  architecture, troubleshooting, upstream engine notes
```

## Status

Alpha, as of 2026-12-12. Linux is the daily driver; Windows is built and
released; macOS is planned.

### Works

- Detection, settings, launch, engine log
- Engine download, build and update from the app
- Memory card profiles, export and import
- Texture packs, the generated Xbox prompt pack and the HD upscale
- SSX Tricky courses: download, prepare from your disc, build the front end

### Depends on the engine build

The launcher only starts the engine; some options need engine code that is
not in upstream `ssx3-decomp` yet. With a stock engine they do nothing or
report a readable error.

| Feature | Engine state |
| --- | --- |
| Race HUD at the screen edges | Upstream, PR #96 |
| Aspect `cover` for the front end | Upstream, PR #95 |
| Batched HD upscale | Upstream, PR #108 |
| Trick spin controls on a stick | Not upstream; local engine branch `s2x3/stick-tricks` |
| Offline texture extraction | Not upstream; local engine branch `s2x3/dump-textures` |
| Tricky event pictures | Not upstream; local engine branch `s2x3/event-pictures` |

### Known issues

- Closing the launcher during a texture job leaves the upscale processes running.
- The HD pack merge and parts of the upscale show no fine-grained progress.
- Some sheets with PlayStation prompts are not matched by the Xbox patch yet.
- The Tricky sky dome and the Tricky music are unfinished.

The full list is in [backlog.md](backlog.md); engine bugs are tracked per note
in [docs/upstream/](docs/upstream/).

### Planned

- Installer wizard with toolchain and disk-space checks
- Controller navigation in the launcher, crash and diagnostics capture
- Performance presets for integrated GPUs
- Tricky audio dub from the user's own disc
- Web companion, no game code hosted
- LAN and online multiplayer, later

See [ROADMAP.md](ROADMAP.md) for the phases and [AGENTS.md](AGENTS.md) for the
split between launcher work and upstream engine fixes.

## Legal

SSX is a trademark of Electronic Arts. s2X3 is an unofficial fan project,
not affiliated with or endorsed by EA. You need your own copy of the game. The
repository contains no ISO and no recompiled game code.

The controller button glyphs are third-party art ("PlayStation Buttons" by
Medevenx); the display face, Tomorrow (SIL OFL 1.1), is bundled with the
source. See [THIRD_PARTY.md](THIRD_PARTY.md) for all notices.

## License

[GPL-3.0-or-later](LICENSE). The engine is MIT licensed by its authors. Keep
the engine notices when you redistribute it.

## Credits

- [ssx3-decomp](https://github.com/andersfischernielsen/ssx3-decomp) by [Anders Fischer Nielsen](https://github.com/andersfischernielsen), MIT.
- [ssx3-decomp-more](https://github.com/npiriou/ssx3-decomp-more) by npiriou for the Tricky plugin.
- [Tauri](https://tauri.app) for the desktop shell.
- [Tomorrow](https://fonts.google.com/specimen/Tomorrow) display face by the Tomorrow Project Authors, SIL OFL 1.1.
- [Silkscreen](https://fonts.google.com/specimen/Silkscreen) pixel face by Jason Kottke, SIL OFL 1.1.
- "PlayStation Buttons" by Medevenx for the controller glyphs.
- The SSX 3 community for testing, saves and feedback.
